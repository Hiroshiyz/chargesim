//! 本機假 CSMS：接受所有樁註冊並印出收到的訊息，方便沒有測試環境時試用模擬器。
//!
//! 執行：`cargo run --example fake_csms`
use chrono::{SecondsFormat, Utc};
use futures_util::{SinkExt, StreamExt};
use serde_json::{Value, json};
use tokio::net::{TcpListener, TcpStream};
use tokio_tungstenite::accept_hdr_async;
use tokio_tungstenite::tungstenite::Message;
use tokio_tungstenite::tungstenite::handshake::server::{Request, Response};
use tokio_tungstenite::tungstenite::http::HeaderValue;

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    let listener = TcpListener::bind("127.0.0.1:9000").await?;
    println!("假 CSMS：ws://127.0.0.1:9000/ocpp");
    loop {
        let (stream, _) = listener.accept().await?;
        tokio::spawn(async move {
            if let Err(error) = serve(stream).await {
                println!("連線結束：{error}");
            }
        });
    }
}

async fn serve(stream: TcpStream) -> anyhow::Result<()> {
    let mut path = String::new();
    #[allow(clippy::result_large_err)] // callback 的型別由 tungstenite 決定
    let callback = |request: &Request, mut response: Response| {
        path = request.uri().path().to_owned();
        response.headers_mut().insert(
            "sec-websocket-protocol",
            HeaderValue::from_static("ocpp1.6"),
        );
        Ok(response)
    };
    let mut socket = accept_hdr_async(stream, callback).await?;
    println!("{path} 已連線");
    while let Some(message) = socket.next().await {
        if let Message::Text(text) = message? {
            println!("{path} → {text}");
            if let Some(reply) = reply(&serde_json::from_str(&text)?) {
                socket.send(Message::text(reply.to_string())).await?;
            }
        }
    }
    println!("{path} 已斷線");
    Ok(())
}

fn reply(frame: &Value) -> Option<Value> {
    let now = Utc::now().to_rfc3339_opts(SecondsFormat::Secs, true);
    let payload = match frame[2].as_str()? {
        "BootNotification" => json!({"status": "Accepted", "currentTime": now, "interval": 30}),
        "Heartbeat" => json!({"currentTime": now}),
        "StatusNotification" => json!({}),
        _ => return None,
    };
    Some(json!([3, frame[1], payload]))
}
