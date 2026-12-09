#![allow(dead_code)] // 各整合測試使用同一組 fixture 的不同部分。
use chargesim::config::Config;
use chargesim::supervisor::Station;
use futures_util::{SinkExt, StreamExt};
use serde_json::{Value, json};
use std::time::Duration;
use tokio::net::{TcpListener, TcpStream};
use tokio::time::timeout;
use tokio_tungstenite::tungstenite::Message;
use tokio_tungstenite::tungstenite::handshake::server::{Request, Response};
use tokio_tungstenite::tungstenite::http::HeaderValue;
use tokio_tungstenite::{WebSocketStream, accept_hdr_async};
pub type TestResult = Result<(), Box<dyn std::error::Error>>;

/// 測試卡住時的保險上限，不是預期的等待時間。
const LIMIT: Duration = Duration::from_secs(10);

pub struct FakeCsms(pub TcpListener);

pub struct Peer {
    pub path: String,
    pub socket: WebSocketStream<TcpStream>,
}

impl FakeCsms {
    /// 啟動假 CSMS 與一個含 `count` 支單槍樁的場站。
    pub async fn with_station(count: usize) -> Result<(Self, Station), Box<dyn std::error::Error>> {
        let listener = TcpListener::bind("127.0.0.1:0").await?;
        let config = Config::parse(&format!(
            r#"
            [simulation]
            seed = 1
            csms_url = "ws://{}/ocpp"
            ramp_up_per_second = 1000
            [station]
            id = "SIM"
            heartbeat_interval = 300
            [[station.chargers]]
            kind = "AC"
            count = {count}
            connectors = 1
            connector_type = "IEC_62196_T1"
            max_power_kw = 7
            vendor = "TestVendor"
            model = "TestModel"
            "#,
            listener.local_addr()?
        ))?;
        let station = Station::start(config).await?;
        Ok((Self(listener), station))
    }

    pub async fn accept(
        &self,
        protocol: Option<&'static str>,
    ) -> Result<Peer, Box<dyn std::error::Error>> {
        let (stream, _) = timeout(LIMIT, self.0.accept()).await??;
        let mut path = String::new();
        #[allow(clippy::result_large_err)] // callback 的型別由 tungstenite 決定
        let callback = |request: &Request, mut response: Response| {
            path = request.uri().path().to_owned();
            assert_eq!(
                request.headers().get("sec-websocket-protocol"),
                Some(&HeaderValue::from_static("ocpp1.6"))
            );
            if let Some(protocol) = protocol {
                response
                    .headers_mut()
                    .insert("sec-websocket-protocol", HeaderValue::from_static(protocol));
            }
            Ok(response)
        };
        let socket = accept_hdr_async(stream, callback).await?;
        Ok(Peer { path, socket })
    }
}

impl Peer {
    /// 收下一筆 CALL，確認 action、回覆，並回傳 payload。
    pub async fn answer(
        &mut self,
        action: &str,
        reply: Value,
    ) -> Result<Value, Box<dyn std::error::Error>> {
        let message = timeout(LIMIT, self.socket.next())
            .await?
            .ok_or("連線已關閉")??;
        let frame: Value = serde_json::from_str(message.to_text()?)?;
        assert_eq!(frame[2], action);
        let response = json!([3, frame[1], reply]).to_string();
        self.socket.send(Message::text(response)).await?;
        Ok(frame[3].clone())
    }

    pub async fn register(&mut self) -> TestResult {
        let boot =
            json!({"status": "Accepted", "currentTime": "2026-12-04T00:00:00Z", "interval": 300});
        self.answer("BootNotification", boot).await?;
        for connector in [0, 1] {
            let payload = self.answer("StatusNotification", json!({})).await?;
            assert_eq!(payload["connectorId"], connector);
            assert_eq!(payload["status"], "Available");
        }
        Ok(())
    }

    pub async fn expect_status(&mut self, status: &str) -> TestResult {
        let payload = self.answer("StatusNotification", json!({})).await?;
        assert_eq!(payload["status"], status);
        Ok(())
    }
}
