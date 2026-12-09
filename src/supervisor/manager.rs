//! 單一管理命令擁有者；不持鎖等待 IO，已接收工作不隨 HTTP 取消。
use std::sync::{Arc, PoisonError, RwLock};
use std::time::Duration;

use tokio::sync::{mpsc, oneshot};
use tokio::time::{Instant, sleep_until};

use super::runtime::Runtime;
use super::{Charger, ChargerPatch, CommandResult, ManagementError, Operation, Site, SitePatch};
use crate::charger::actor::{self, SpawnOptions};
use crate::charger::session::Profile;
use crate::clock::Now;
use crate::config::{ChargerGroup, MAX_CHARGERS, Simulation, Station as SiteConfig};
use crate::ocpp_log::OcppLog;

#[derive(Debug)]
pub(super) struct Request {
    pub mutation: Mutation,
    pub reply: oneshot::Sender<Result<Outcome, ManagementError>>,
}

#[derive(Debug)]
pub(super) enum Mutation {
    Create(SiteConfig),
    UpdateSite(String, SitePatch),
    RemoveSite(String),
    Add(Option<String>, ChargerGroup),
    Remove(String),
    UpdateCharger(String, ChargerPatch),
    Operate(String, Operation),
    Batch(String, Operation),
    Shutdown,
}

#[derive(Debug)]
pub(super) enum Outcome {
    Unit,
    Ids(Vec<String>),
    Batch(Vec<CommandResult>),
}

pub(super) struct Device {
    pub view: Charger,
    pub runtime: Option<Runtime>,
    pub seed: u64,
}

pub(super) struct ManagedSite {
    pub(super) view: Site,
    pub(super) devices: Vec<Device>,
    seed: u64,
}

pub(super) struct Manager {
    simulation: Simulation,
    pub(super) sites: Vec<ManagedSite>,
    views: Arc<RwLock<Vec<Site>>>,
    pub(super) log: Arc<OcppLog>,
    next_start: Option<Instant>,
}

impl Manager {
    pub fn new(simulation: Simulation, views: Arc<RwLock<Vec<Site>>>, log: Arc<OcppLog>) -> Self {
        Self {
            simulation,
            sites: Vec::new(),
            views,
            log,
            next_start: None,
        }
    }

    pub async fn run(&mut self, mut requests: mpsc::Receiver<Request>) {
        while let Some(request) = requests.recv().await {
            let shutdown = matches!(request.mutation, Mutation::Shutdown);
            let result = self.execute(request.mutation).await;
            self.publish();
            // 回覆端可能已取消；管理工作仍已完成，無須回滾。
            let _ = request.reply.send(result);
            if shutdown {
                return;
            }
        }
        self.shutdown().await;
    }

    // 命令分派保留完整 match，便於檢查每種修改是否經過同一管理佇列。
    async fn execute(&mut self, mutation: Mutation) -> Result<Outcome, ManagementError> {
        match mutation {
            Mutation::Create(site) => self.create(site).await?,
            Mutation::UpdateSite(id, patch) => {
                let index = self.site_index(&id)?;
                let site = &mut self.sites[index].view;
                if let Some(name) = patch.name {
                    site.name = name;
                }
                if let Some(description) = patch.description {
                    site.description = description;
                }
                site.updated_at = Now::read().utc.to_rfc3339();
            }
            Mutation::RemoveSite(id) => self.remove_site(&id).await?,
            Mutation::Add(site, group) => {
                let index = match site {
                    Some(id) => self.site_index(&id)?,
                    None if self.sites.len() == 1 => 0,
                    None => return Err(ManagementError::SiteRequired),
                };
                return self.add(index, group).await.map(Outcome::Ids);
            }
            Mutation::Remove(id) => {
                let (s, d) = self.device_index(&id)?;
                let result = self.stop_device(s, d).await;
                self.sites[s].devices.remove(d);
                result?;
            }
            Mutation::UpdateCharger(id, patch) => {
                let (s, d) = self.device_index(&id)?;
                let device = &mut self.sites[s].devices[d];
                if !device.view.stopped {
                    return Err(ManagementError::MustStop);
                }
                let mut candidate = device.view.clone();
                patch.apply(&mut candidate)?;
                device.view = candidate;
            }
            Mutation::Operate(id, operation) => {
                let (s, d) = self.device_index(&id)?;
                self.operate(s, d, operation).await?;
            }
            Mutation::Batch(id, operation) => {
                let index = self.site_index(&id)?;
                return Ok(Outcome::Batch(self.batch(index, operation).await));
            }
            Mutation::Shutdown => self.shutdown().await,
        }
        Ok(Outcome::Unit)
    }

    pub async fn create(&mut self, config: SiteConfig) -> Result<(), ManagementError> {
        config.validate()?;
        if self.sites.iter().any(|s| s.view.id == config.id) {
            return Err(ManagementError::DuplicateSite);
        }
        let requested = config
            .chargers
            .iter()
            .fold(0_usize, |n, g| n.saturating_add(g.count));
        self.check_capacity(requested)?;
        let time = Now::read().utc.to_rfc3339();
        let seed = if self.sites.is_empty() {
            self.simulation.seed
        } else {
            // 固定 FNV-1a；不使用帶隨機 seed 的 HashMap hasher。
            config.id.bytes().fold(self.simulation.seed, |n, b| {
                (n ^ u64::from(b)).wrapping_mul(1_099_511_628_211)
            })
        };
        let index = self.sites.len();
        self.sites.push(ManagedSite {
            seed,
            devices: Vec::new(),
            view: Site {
                name: if config.name.is_empty() {
                    config.id.clone()
                } else {
                    config.name
                },
                id: config.id,
                description: config.description,
                created_at: time.clone(),
                updated_at: time,
                heartbeat_interval: config.heartbeat_interval,
                chargers: Vec::new(),
                stopping: false,
            },
        });
        self.publish();
        for group in config.chargers {
            self.add(index, group).await?;
        }
        Ok(())
    }

    async fn add(
        &mut self,
        site: usize,
        group: ChargerGroup,
    ) -> Result<Vec<String>, ManagementError> {
        group.validate()?;
        self.check_capacity(group.count)?;
        let mut ids = Vec::new();
        for _ in 0..group.count {
            self.ramp().await;
            let target = &self.sites[site];
            let number = (1..=MAX_CHARGERS)
                .find(|n| {
                    let id = format!("{}-CP{n:03}", target.view.id);
                    target.devices.iter().all(|d| d.view.id != id)
                })
                .ok_or(ManagementError::Full)?;
            let id = format!("{}-CP{number:03}", target.view.id);
            let seed = target.seed.wrapping_add(number as u64 - 1);
            let csms_url = self.simulation.csms_url.trim_end_matches('/').to_owned();
            let mut spec = group.clone();
            spec.count = 1;
            let options = SpawnOptions {
                id: id.clone(),
                site_id: target.view.id.clone(),
                url: format!("{csms_url}/{id}"),
                seed,
                profile: Profile {
                    vendor: spec.vendor.clone(),
                    model: spec.model.clone(),
                    connectors: spec.connectors,
                    default_heartbeat: Duration::from_secs(target.view.heartbeat_interval.into()),
                },
                log: self.log.clone(),
            };
            let (handle, task) = actor::spawn_in_site(options);
            let view = Charger {
                id: id.clone(),
                site_id: target.view.id.clone(),
                url: format!("{csms_url}/{id}"),
                csms_url,
                heartbeat_interval: target.view.heartbeat_interval,
                spec,
                handle: handle.clone(),
                stopped: false,
                stopping: false,
            };
            self.sites[site].devices.push(Device {
                view,
                seed,
                runtime: Some(Runtime::new(handle, task)),
            });
            ids.push(id);
            self.publish();
        }
        Ok(ids)
    }

    pub(super) async fn ramp(&mut self) {
        if let Some(due) = self.next_start {
            sleep_until(due).await;
        }
        self.next_start =
            Some(Instant::now() + Duration::from_secs(1) / self.simulation.ramp_up_per_second);
    }

    pub(super) fn site_index(&self, id: &str) -> Result<usize, ManagementError> {
        self.sites
            .iter()
            .position(|s| s.view.id == id)
            .ok_or(ManagementError::UnknownSite)
    }

    pub(super) fn device_index(&self, id: &str) -> Result<(usize, usize), ManagementError> {
        self.sites
            .iter()
            .enumerate()
            .find_map(|(s, site)| {
                site.devices
                    .iter()
                    .position(|d| d.view.id == id)
                    .map(|d| (s, d))
            })
            .ok_or(ManagementError::UnknownCharger)
    }

    fn check_capacity(&self, requested: usize) -> Result<(), ManagementError> {
        let total: usize = self.sites.iter().map(|site| site.devices.len()).sum();
        if requested > MAX_CHARGERS.saturating_sub(total) {
            Err(ManagementError::Full)
        } else {
            Ok(())
        }
    }

    pub(super) fn publish(&self) {
        let sites = self
            .sites
            .iter()
            .map(|site| {
                let mut view = site.view.clone();
                view.chargers = site
                    .devices
                    .iter()
                    .map(|device| device.view.clone())
                    .collect();
                view.chargers.sort_by(|a, b| a.id.cmp(&b.id));
                view
            })
            .collect();
        *self.views.write().unwrap_or_else(PoisonError::into_inner) = sites;
    }
}

#[cfg(test)]
#[path = "manager_tests.rs"]
mod tests;
