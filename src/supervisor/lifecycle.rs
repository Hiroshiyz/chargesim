//! 設備啟停、站級批次與回收；所有修改由管理佇列序列化。
use super::manager::Manager;
use super::runtime::Runtime;
use super::{CommandResult, ManagementError, Operation};
use crate::charger::actor::{self, SpawnOptions};
use crate::charger::session::Profile;
use futures_util::{StreamExt, stream};
use std::time::Duration;
impl Manager {
    pub(super) async fn operate(
        &mut self,
        s: usize,
        d: usize,
        operation: Operation,
    ) -> Result<(), ManagementError> {
        match operation {
            Operation::Stop => self.stop_device(s, d).await,
            Operation::Start => {
                if self.sites[s].devices[d].view.handle.is_running() {
                    return Ok(());
                }
                // 失敗的舊 Runtime 也須先 join，才可重用 Identity。
                if let Err(error) = self.stop_device(s, d).await {
                    tracing::warn!(%error, "重啟前回收舊 Runtime");
                }
                self.ramp().await;
                let device = &mut self.sites[s].devices[d];
                let c = &mut device.view;
                let options = SpawnOptions {
                    id: c.id.clone(),
                    site_id: c.site_id.clone(),
                    url: c.url.clone(),
                    seed: device.seed,
                    profile: Profile {
                        vendor: c.spec.vendor.clone(),
                        model: c.spec.model.clone(),
                        connectors: c.spec.connectors,
                        default_heartbeat: Duration::from_secs(c.heartbeat_interval.into()),
                    },
                    log: self.log.clone(),
                };
                let (handle, task) = actor::spawn_in_site(options);
                c.handle = handle.clone();
                c.stopped = false;
                device.runtime = Some(Runtime::new(handle, task));
                Ok(())
            }
            Operation::Connect | Operation::Disconnect => {
                let command = if matches!(operation, Operation::Connect) {
                    crate::charger::actor::ChargerCommand::Connect
                } else {
                    crate::charger::actor::ChargerCommand::Disconnect
                };
                control(&self.sites[s].devices[d].view.handle, command).await
            }
        }
    }

    pub(super) async fn stop_device(&mut self, s: usize, d: usize) -> Result<(), ManagementError> {
        let device = &mut self.sites[s].devices[d];
        device.view.handle.shutdown();
        device.view.stopping = true;
        let runtime = device.runtime.take();
        self.publish();
        let result = match runtime {
            Some(runtime) => runtime.stop().await,
            None => Ok(()),
        };
        self.sites[s].devices[d].view.stopped = true;
        self.sites[s].devices[d].view.stopping = false;
        result
    }

    pub(super) async fn batch(&mut self, s: usize, operation: Operation) -> Vec<CommandResult> {
        if matches!(operation, Operation::Start) {
            let mut results = Vec::new();
            for d in 0..self.sites[s].devices.len() {
                let id = self.sites[s].devices[d].view.id.clone();
                results.push(command_result(id, self.operate(s, d, operation).await));
                self.publish();
            }
            return results;
        }
        let work: Vec<_> = self.sites[s]
            .devices
            .iter_mut()
            .map(|device| {
                let runtime = if matches!(operation, Operation::Stop) {
                    device.view.handle.shutdown();
                    device.view.stopping = true;
                    device.runtime.take()
                } else {
                    None
                };
                (device.view.id.clone(), device.view.handle.clone(), runtime)
            })
            .collect();
        self.publish();
        let results = stream::iter(work)
            .map(|(id, handle, runtime)| async move {
                let result = match operation {
                    Operation::Stop => match runtime {
                        Some(runtime) => runtime.stop().await,
                        None => Ok(()),
                    },
                    Operation::Connect => {
                        control(&handle, crate::charger::actor::ChargerCommand::Connect).await
                    }
                    _ => control(&handle, crate::charger::actor::ChargerCommand::Disconnect).await,
                };
                command_result(id, result)
            })
            .buffer_unordered(8)
            .collect()
            .await;
        if matches!(operation, Operation::Stop) {
            for device in &mut self.sites[s].devices {
                device.view.stopped = true;
                device.view.stopping = false;
            }
        }
        results
    }

    pub(super) async fn remove_site(&mut self, id: &str) -> Result<(), ManagementError> {
        let s = self.site_index(id)?;
        self.sites[s].view.stopping = true;
        self.publish();
        let results = self.batch(s, Operation::Stop).await;
        self.sites.remove(s);
        let errors: Vec<_> = results.into_iter().filter_map(|r| r.error).collect();
        if errors.is_empty() {
            Ok(())
        } else {
            Err(ManagementError::Task(errors.join("；")))
        }
    }

    pub(super) async fn shutdown(&mut self) {
        for s in 0..self.sites.len() {
            for result in self.batch(s, Operation::Stop).await {
                if let Some(error) = result.error {
                    tracing::error!(charger_id = result.id, %error, "關閉設備異常");
                }
            }
        }
        self.sites.clear();
        self.publish();
    }
}

fn command_result(id: String, result: Result<(), ManagementError>) -> CommandResult {
    CommandResult {
        id,
        success: result.is_ok(),
        error: result.err().map(|error| error.to_string()),
    }
}

async fn control(
    handle: &crate::charger::actor::ChargerHandle,
    command: crate::charger::actor::ChargerCommand,
) -> Result<(), ManagementError> {
    tokio::time::timeout(Duration::from_secs(5), handle.send(command))
        .await
        .map_err(|_| ManagementError::CommandTimeout)??;
    Ok(())
}
