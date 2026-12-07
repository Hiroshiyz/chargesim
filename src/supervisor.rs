//! 建立並監看場站內的所有樁。
use std::sync::Arc;
use std::time::Duration;

use tokio::task::JoinHandle;
use tokio::time::{sleep, timeout};

use crate::charger::actor::{self, ChargerHandle};
use crate::charger::session::Profile;
use crate::config::{ChargerGroup, Config};

/// 關閉時等待每支樁送出 close frame 的上限。
const SHUTDOWN_TIMEOUT: Duration = Duration::from_secs(5);

/// 一支執行中的樁：規格加上操作入口。
#[derive(Debug, Clone)]
pub struct Charger {
    pub id: String,
    pub spec: ChargerGroup,
    pub handle: ChargerHandle,
}

/// 執行中的場站。
#[derive(Debug)]
pub struct StationRuntime {
    /// 依 Charge Point ID 順序排列的唯讀清單。
    pub chargers: Arc<[Charger]>,
    tasks: Vec<JoinHandle<()>>,
}

/// 依 `ramp_up_per_second` 逐步啟動設定內的所有樁。
pub async fn start(config: &Config) -> StationRuntime {
    let pause = Duration::from_secs(1) / config.simulation.ramp_up_per_second;
    let base_url = config.simulation.csms_url.trim_end_matches('/');
    let mut chargers = Vec::new();
    let mut tasks = Vec::new();
    for (index, (id, spec)) in (0_u64..).zip(config.station.charge_points()) {
        if index > 0 {
            sleep(pause).await;
        }
        let profile = Profile {
            vendor: spec.vendor.clone(),
            model: spec.model.clone(),
            connectors: spec.connectors,
            default_heartbeat: Duration::from_secs(config.station.heartbeat_interval.into()),
        };
        // 每支樁用不同 seed，重連 jitter 才會錯開。
        let seed = config.simulation.seed.wrapping_add(index);
        let (handle, task) = actor::spawn(&id, format!("{base_url}/{id}"), seed, profile);
        tasks.push(watch_task(id.clone(), task));
        chargers.push(Charger {
            id,
            spec: spec.clone(),
            handle,
        });
    }
    StationRuntime {
        chargers: chargers.into(),
        tasks,
    }
}

/// 單支樁 panic 時留下紀錄，其他樁不受影響。
fn watch_task(id: String, task: JoinHandle<()>) -> JoinHandle<()> {
    tokio::spawn(async move {
        if let Err(error) = task.await {
            tracing::error!(charge_point_id = id, %error, "樁的 Task 異常結束");
        }
    })
}

impl StationRuntime {
    /// 關閉所有樁。呼叫前必須先丟棄其他持有 `chargers` 的地方，否則會等到逾時。
    pub async fn shutdown(self) {
        drop(self.chargers);
        let finished = async {
            for task in self.tasks {
                if let Err(error) = task.await {
                    tracing::error!(%error, "監看 Task 異常結束");
                }
            }
        };
        if timeout(SHUTDOWN_TIMEOUT, finished).await.is_err() {
            tracing::warn!("部分樁未在期限內關閉，直接結束");
        }
    }
}
