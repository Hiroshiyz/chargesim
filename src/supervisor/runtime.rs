//! Runtime 生命週期：獨占 JoinHandle，逾時後 abort 並等待回收。
use std::time::Duration;

use tokio::task::JoinHandle;
use tokio::time::timeout;

use super::ManagementError;
use crate::charger::actor::ChargerHandle;

const SHUTDOWN_TIMEOUT: Duration = Duration::from_secs(15);

pub(super) struct Runtime {
    pub handle: ChargerHandle,
    task: JoinHandle<()>,
}

impl Runtime {
    pub fn new(handle: ChargerHandle, task: JoinHandle<()>) -> Self {
        Self { handle, task }
    }

    pub async fn stop(mut self) -> Result<(), ManagementError> {
        self.handle.shutdown();
        match timeout(SHUTDOWN_TIMEOUT, &mut self.task).await {
            Ok(Ok(())) => Ok(()),
            Ok(Err(error)) => Err(ManagementError::Task(error.to_string())),
            Err(_) => {
                self.task.abort();
                // abort 後仍等待 JoinHandle，確保 future 與 WebSocket 已釋放。
                if let Err(error) = (&mut self.task).await
                    && !error.is_cancelled()
                {
                    tracing::error!(%error, "強制回收 Runtime 失敗");
                }
                Err(ManagementError::Timeout)
            }
        }
    }
}

impl Drop for Runtime {
    fn drop(&mut self) {
        // 初始化取消或管理者 panic 時也不留下 detached 設備 task。
        self.task.abort();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::charger::{actor, session::Profile};
    use std::sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    };

    fn spawn() -> (ChargerHandle, JoinHandle<()>) {
        actor::spawn(
            "SIM-CP001",
            "ws://127.0.0.1:1/ocpp/SIM-CP001".into(),
            1,
            Profile {
                vendor: "Test".into(),
                model: "Test".into(),
                connectors: 1,
                default_heartbeat: Duration::from_secs(300),
            },
            Arc::default(),
        )
    }

    /// MS-08：外部 handle 不妨礙明確停止，JoinHandle 已回收才回覆。
    #[tokio::test(start_paused = true)]
    async fn stop_reclaims_task_with_external_handles() {
        let (handle, task) = spawn();
        let external = handle.clone();
        Runtime::new(handle, task).stop().await.unwrap();
        assert!(!external.is_running());
        assert!(!external.snapshot().connected);
    }

    /// MS-08：卡住的 IO 工作逾時後，必須 abort 並等待 future 的 Drop。
    #[tokio::test(start_paused = true)]
    async fn timeout_aborts_and_awaits_the_stalled_task() {
        let (handle, actual) = spawn();
        handle.shutdown();
        actual.await.unwrap();
        let dropped = Arc::new(AtomicBool::new(false));
        struct Guard(Arc<AtomicBool>);
        impl Drop for Guard {
            fn drop(&mut self) {
                self.0.store(true, Ordering::SeqCst);
            }
        }
        let flag = dropped.clone();
        let stalled = tokio::spawn(async move {
            let _guard = Guard(flag);
            std::future::pending::<()>().await;
        });
        tokio::task::yield_now().await;
        assert!(matches!(
            Runtime::new(handle, stalled).stop().await,
            Err(ManagementError::Timeout)
        ));
        assert!(dropped.load(Ordering::SeqCst));
    }
}
