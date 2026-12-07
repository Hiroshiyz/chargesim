//! 單支樁的狀態 Task：唯一擁有 [`Session`]，依序處理命令、連線事件與計時。
use std::sync::Arc;

use serde::Serialize;
use tokio::sync::mpsc::{self, Receiver, Sender};
use tokio::sync::{oneshot, watch};
use tokio::task::JoinHandle;
use tokio::time::{Instant, sleep_until};
use tracing::Instrument;

use super::connector::ConnectorEvent;
use super::session::{CommandError, Profile, Registration, Session};
use crate::clock::Now;
use crate::ocpp::status_notification::ChargePointStatus;
use crate::ocpp_log::{Direction, OcppLog};
use crate::transport::{self, IoCommand, IoEvent};

const CHANNEL_CAPACITY: usize = 64;

/// 外部（API、GUI、之後的 TUI）能對一支樁做的操作。
#[derive(Debug, Clone, Copy)]
pub enum ChargerCommand {
    Plug(usize),
    Unplug(usize),
    /// 整樁故障，例如按下緊急停止。
    Fault,
    ClearFault,
    FaultConnector(usize),
    ClearConnectorFault(usize),
    /// 模擬網路中斷，直到 [`ChargerCommand::Connect`] 才恢復。
    Disconnect,
    Connect,
}

/// 命令沒有執行的原因。
#[derive(Debug, thiserror::Error)]
pub enum ControlError {
    #[error(transparent)]
    Rejected(#[from] CommandError),
    #[error("樁的 Task 已停止")]
    Stopped,
}

/// 某一刻的樁狀態，提供給外部讀取。
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Snapshot {
    /// 模擬的網路是否接通；接通但 `connected` 為 false 代表正在重連。
    pub network: bool,
    pub connected: bool,
    pub registration: Registration,
    pub heartbeat_seconds: u64,
    pub status: ChargePointStatus,
    /// 依槍號排列，第一個是 1 號槍。
    pub connectors: Vec<ChargePointStatus>,
}

impl Snapshot {
    fn of(session: &Session, network: bool) -> Self {
        let mut statuses = session.statuses();
        Self {
            network,
            connected: session.connection().is_some(),
            registration: session.registration(),
            heartbeat_seconds: session.heartbeat_interval().as_secs(),
            status: statuses.next().unwrap_or(ChargePointStatus::Unavailable),
            connectors: statuses.collect(),
        }
    }
}

type Envelope = (ChargerCommand, oneshot::Sender<Result<(), ControlError>>);

/// 操作一支樁的入口。所有 handle 都被丟棄後，該樁會關閉連線並結束。
#[derive(Debug, Clone)]
pub struct ChargerHandle {
    commands: Sender<Envelope>,
    snapshot: watch::Receiver<Snapshot>,
}

impl ChargerHandle {
    /// 送出命令並等待執行結果。
    ///
    /// # Errors
    /// 命令不合法或 Task 已停止。
    pub async fn send(&self, command: ChargerCommand) -> Result<(), ControlError> {
        let (reply, result) = oneshot::channel();
        self.commands
            .send((command, reply))
            .await
            .map_err(|_| ControlError::Stopped)?;
        result.await.map_err(|_| ControlError::Stopped)?
    }

    /// 最新狀態；Task 已停止時一律視為離線。
    pub fn snapshot(&self) -> Snapshot {
        let mut snapshot = self.snapshot.borrow().clone();
        snapshot.connected &= self.snapshot.has_changed().is_ok();
        snapshot
    }
}

/// 啟動一支樁的狀態 Task 與 IO Task。兩者都結束後 `JoinHandle` 才完成。
pub fn spawn(
    id: &str,
    url: String,
    seed: u64,
    profile: Profile,
    log: Arc<OcppLog>,
) -> (ChargerHandle, JoinHandle<()>) {
    let (command_tx, command_rx) = mpsc::channel(CHANNEL_CAPACITY);
    let (event_tx, event_rx) = mpsc::channel(CHANNEL_CAPACITY);
    let (io_tx, io_rx) = mpsc::channel(CHANNEL_CAPACITY);
    let (network_tx, network_rx) = watch::channel(true);
    let session = Session::new(profile, Now::read());
    let (snapshot_tx, snapshot_rx) = watch::channel(Snapshot::of(&session, true));
    let actor = Actor {
        id: id.to_owned(),
        session,
        log,
        network: network_tx,
        io: io_tx,
        snapshot: snapshot_tx,
    };
    let span = tracing::info_span!("charger", charge_point_id = id);
    let task = async move {
        // 任一邊結束都會關閉對應的 Channel，另一邊隨之結束。
        tokio::join!(
            actor.run(command_rx, event_rx),
            transport::run(url, seed, event_tx, io_rx, network_rx)
        );
    };
    let handle = ChargerHandle {
        commands: command_tx,
        snapshot: snapshot_rx,
    };
    (handle, tokio::spawn(task.instrument(span)))
}

struct Actor {
    id: String,
    session: Session,
    log: Arc<OcppLog>,
    network: watch::Sender<bool>,
    io: Sender<IoCommand>,
    snapshot: watch::Sender<Snapshot>,
}

impl Actor {
    async fn run(mut self, mut commands: Receiver<Envelope>, mut events: Receiver<IoEvent>) {
        loop {
            let deadline = self.session.next_deadline().map(Instant::from_std);
            tokio::select! {
                command = commands.recv() => match command {
                    Some((command, reply)) => {
                        let result = self.execute(command);
                        self.publish();
                        // 呼叫端可能已放棄等待；命令已經執行，回覆送不到不影響狀態。
                        let _ = reply.send(result);
                    }
                    None => return,
                },
                event = events.recv() => match event {
                    Some(event) => self.on_event(event),
                    None => return,
                },
                () = wait_until(deadline) => {}
            }
            self.flush();
            self.publish();
        }
    }

    fn execute(&mut self, command: ChargerCommand) -> Result<(), ControlError> {
        let now = Now::read();
        tracing::info!(?command, "執行命令");
        match command {
            ChargerCommand::Plug(id) => self.session.apply(id, ConnectorEvent::Plug, now)?,
            ChargerCommand::Unplug(id) => self.session.apply(id, ConnectorEvent::Unplug, now)?,
            ChargerCommand::Fault => self.session.apply_all(ConnectorEvent::Fault, now)?,
            ChargerCommand::ClearFault => {
                self.session.apply_all(ConnectorEvent::ClearFault, now)?
            }
            ChargerCommand::FaultConnector(id) => {
                self.session.apply(id, ConnectorEvent::Fault, now)?
            }
            ChargerCommand::ClearConnectorFault(id) => {
                self.session.apply(id, ConnectorEvent::ClearFault, now)?
            }
            ChargerCommand::Disconnect => {
                self.network.send_replace(false);
            }
            ChargerCommand::Connect => {
                self.network.send_replace(true);
            }
        }
        Ok(())
    }

    fn on_event(&mut self, event: IoEvent) {
        let now = Now::read();
        match event {
            IoEvent::Connected { connection } => self.session.on_connected(connection, now),
            IoEvent::Disconnected { connection } => self.session.on_disconnected(connection, now),
            IoEvent::Text { connection, text } => {
                self.log.record(&self.id, Direction::Rx, &text, now.utc);
                if let Some(text) = self.session.on_text(connection, &text, now) {
                    self.send(connection, text, now);
                }
            }
        }
    }

    fn flush(&mut self) {
        let now = Now::read();
        self.session.on_tick(now);
        if let Some(text) = self.session.poll_send(now)
            && let Some(connection) = self.session.connection()
        {
            self.send(connection, text, now);
        }
    }

    /// 不等待 IO Task，避免雙方 Channel 都滿時互等；送不進去的 CALL 會在 30 秒後逾時。
    fn send(&self, connection: u64, text: String, now: Now) {
        match self.io.try_reserve() {
            Ok(permit) => {
                self.log.record(&self.id, Direction::Tx, &text, now.utc);
                permit.send(IoCommand { connection, text });
            }
            Err(error) => tracing::error!(%error, "無法交給 IO Task，訊息遺失"),
        }
    }

    fn publish(&self) {
        let next = Snapshot::of(&self.session, *self.network.borrow());
        self.snapshot.send_if_modified(|current| {
            let changed = *current != next;
            *current = next;
            changed
        });
    }
}

async fn wait_until(deadline: Option<Instant>) {
    match deadline {
        Some(deadline) => sleep_until(deadline).await,
        None => std::future::pending().await,
    }
}
