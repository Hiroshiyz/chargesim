//! 單支樁的 WebSocket IO Task（ADR-0001）。只負責撥號、讀寫與重連，不解讀 OCPP 內容。
//!
//! 命令 Channel 關閉時，IO Task 會關閉連線並結束。
mod backoff;

use std::time::Duration;

use futures_util::{SinkExt, StreamExt};
use tokio::net::TcpStream;
use tokio::sync::mpsc::{Receiver, Sender};
use tokio::time::{sleep, timeout};
use tokio_tungstenite::tungstenite::Message;
use tokio_tungstenite::tungstenite::client::IntoClientRequest;
use tokio_tungstenite::tungstenite::http::HeaderValue;
use tokio_tungstenite::tungstenite::http::header::SEC_WEBSOCKET_PROTOCOL;
use tokio_tungstenite::{MaybeTlsStream, WebSocketStream, connect_async};

use backoff::Backoff;

const SUBPROTOCOL: &str = "ocpp1.6";
const CONNECT_TIMEOUT: Duration = Duration::from_secs(30);
const WRITE_TIMEOUT: Duration = Duration::from_secs(10);

type Socket = WebSocketStream<MaybeTlsStream<TcpStream>>;

/// IO Task 回報給狀態 Task 的事件；`connection` 是連線世代，每次連上線加一。
#[derive(Debug)]
pub enum IoEvent {
    Connected { connection: u64 },
    Text { connection: u64, text: String },
    Disconnected { connection: u64 },
}

/// 狀態 Task 給 IO Task 的指令；世代不符的指令會被丟棄。
#[derive(Debug)]
pub enum IoCommand {
    Send { connection: u64, text: String },
    Disconnect { connection: u64 },
}

/// 連線結束的原因：重新撥號，或整個 IO Task 結束。
enum Ended {
    Reconnect,
    Shutdown,
}

/// 持續維持連線，直到狀態 Task 結束。
pub async fn run(
    url: String,
    seed: u64,
    events: Sender<IoEvent>,
    mut commands: Receiver<IoCommand>,
) {
    let mut backoff = Backoff::new(seed);
    let mut connection = 0;
    loop {
        let dialed = tokio::select! {
            result = dial(&url) => result,
            () = closed(&mut commands) => return,
        };
        match dialed {
            Ok(socket) => {
                connection += 1;
                tracing::info!(connection, "WebSocket 已連線");
                let ended = serve(socket, connection, &events, &mut commands, &mut backoff).await;
                if matches!(ended, Ended::Shutdown) {
                    return;
                }
            }
            Err(error) => tracing::warn!(%error, "連線失敗"),
        }
        let delay = backoff.next_delay();
        tracing::info!(?delay, "等待重新連線");
        tokio::select! {
            () = sleep(delay) => {}
            () = closed(&mut commands) => return,
        }
    }
}

/// 離線期間丟棄殘留指令，直到 Channel 關閉才完成。
async fn closed(commands: &mut Receiver<IoCommand>) {
    while commands.recv().await.is_some() {}
}

async fn dial(url: &str) -> anyhow::Result<Socket> {
    let mut request = url.into_client_request()?;
    request.headers_mut().insert(
        SEC_WEBSOCKET_PROTOCOL,
        HeaderValue::from_static(SUBPROTOCOL),
    );
    let (socket, response) = timeout(CONNECT_TIMEOUT, connect_async(request)).await??;
    let accepted = response.headers().get(SEC_WEBSOCKET_PROTOCOL);
    anyhow::ensure!(
        accepted.is_some_and(|protocol| protocol == SUBPROTOCOL),
        "CSMS 沒有同意子協定 {SUBPROTOCOL}"
    );
    Ok(socket)
}

async fn serve(
    mut socket: Socket,
    connection: u64,
    events: &Sender<IoEvent>,
    commands: &mut Receiver<IoCommand>,
    backoff: &mut Backoff,
) -> Ended {
    if events
        .send(IoEvent::Connected { connection })
        .await
        .is_err()
    {
        return Ended::Shutdown;
    }
    let ended = pump(&mut socket, connection, events, commands, backoff).await;
    // 盡力送出 close frame；對方已斷線時失敗是正常的，不影響後續流程。
    if let Ok(Err(error)) = timeout(WRITE_TIMEOUT, socket.close(None)).await {
        tracing::debug!(%error, "關閉連線時對方已離線");
    }
    tracing::info!(connection, "WebSocket 已斷線");
    match events.send(IoEvent::Disconnected { connection }).await {
        Ok(()) => ended,
        Err(_) => Ended::Shutdown,
    }
}

async fn pump(
    socket: &mut Socket,
    connection: u64,
    events: &Sender<IoEvent>,
    commands: &mut Receiver<IoCommand>,
    backoff: &mut Backoff,
) -> Ended {
    loop {
        tokio::select! {
            command = commands.recv() => match command {
                None => return Ended::Shutdown,
                Some(IoCommand::Disconnect { connection: target }) if target == connection => {
                    return Ended::Reconnect;
                }
                Some(IoCommand::Send { connection: target, text }) if target == connection => {
                    if !write(socket, text).await {
                        return Ended::Reconnect;
                    }
                }
                Some(stale) => tracing::debug!(?stale, "丟棄舊連線的指令"),
            },
            message = socket.next() => match message {
                Some(Ok(Message::Text(text))) => {
                    backoff.reset();
                    let event = IoEvent::Text { connection, text: text.to_string() };
                    if events.send(event).await.is_err() {
                        return Ended::Shutdown;
                    }
                }
                Some(Ok(Message::Close(_))) | None => return Ended::Reconnect,
                // ping／pong 由 tungstenite 處理；OCPP-J 不使用 binary frame。
                Some(Ok(_)) => {}
                Some(Err(error)) => {
                    tracing::warn!(%error, "讀取失敗");
                    return Ended::Reconnect;
                }
            },
        }
    }
}

async fn write(socket: &mut Socket, text: String) -> bool {
    match timeout(WRITE_TIMEOUT, socket.send(Message::text(text))).await {
        Ok(Ok(())) => true,
        Ok(Err(error)) => {
            tracing::warn!(%error, "寫入失敗");
            false
        }
        Err(_) => {
            tracing::warn!("寫入逾時");
            false
        }
    }
}
