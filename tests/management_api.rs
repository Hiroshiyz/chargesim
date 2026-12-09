//! MS-01、02、05、07、11：透過真實 HTTP 入口驗證多站契約。
mod common;
use chargesim::{api, config::Config, supervisor::Simulator};
use common::TestResult;
use serde_json::{Value, json};
use std::sync::Arc;
use std::time::Duration;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::{TcpListener, TcpStream};
use tokio::task::JoinHandle;
use tokio::time::timeout;

struct Server {
    simulator: Arc<Simulator>,
    address: std::net::SocketAddr,
    task: JoinHandle<()>,
}

impl Server {
    async fn start(config: Config) -> Result<Self, Box<dyn std::error::Error>> {
        let simulator = Simulator::start(config).await?;
        let listener = TcpListener::bind("127.0.0.1:0").await?;
        let address = listener.local_addr()?;
        let router = api::router(simulator.clone());
        let task = tokio::spawn(async move {
            axum::serve(listener, router).await.unwrap();
        });
        Ok(Self {
            simulator,
            address,
            task,
        })
    }

    async fn request(
        &self,
        method: &str,
        path: &str,
        body: Value,
    ) -> Result<(u16, String), Box<dyn std::error::Error>> {
        let mut connection = TcpStream::connect(self.address).await?;
        let body = if body.is_null() {
            String::new()
        } else {
            body.to_string()
        };
        let request = format!(
            "{method} {path} HTTP/1.1\r\nHost: {}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
            self.address,
            body.len()
        );
        connection.write_all(request.as_bytes()).await?;
        let mut response = Vec::new();
        timeout(
            Duration::from_secs(20),
            connection.read_to_end(&mut response),
        )
        .await??;
        let response = String::from_utf8(response)?;
        let (headers, body) = response
            .split_once("\r\n\r\n")
            .ok_or("missing HTTP headers")?;
        let status = headers
            .split_whitespace()
            .nth(1)
            .ok_or("missing status")?
            .parse()?;
        Ok((status, body.to_owned()))
    }
}

impl Drop for Server {
    fn drop(&mut self) {
        self.task.abort();
    }
}

fn empty_config() -> Config {
    Config::parse(
        r#"sites = []
        [simulation]
        seed = 42
        csms_url = "ws://127.0.0.1:1/ocpp"
        ramp_up_per_second = 1000
    "#,
    )
    .unwrap()
}

fn spec() -> Value {
    json!({"kind":"AC", "count":1, "connectors":1, "connector_type":"IEC_62196_T1", "max_power_kw":7,
        "vendor":"ChargeSim", "model":"AC-7"})
}

/// MS-01、05、07、11、13：巢狀建立、篩選、metadata、編輯條件、功率未知與識別不可修改。
#[tokio::test]
async fn site_and_charger_routes_preserve_scope_and_validate_edits() -> TestResult {
    let server = Server::start(empty_config()).await?;
    assert_eq!(server.request("POST", "/chargers", spec()).await?.0, 400);
    for id in ["SIM-A", "SIM-B"] {
        let site =
            json!({"id":id,"name":id,"description":"測試","heartbeat_interval":300,"chargers":[]});
        assert_eq!(server.request("POST", "/sites", site).await?.0, 201);
    }
    assert_eq!(
        server
            .request(
                "POST",
                "/sites",
                json!({"id":"SIM-A","heartbeat_interval":300})
            )
            .await?
            .0,
        409
    );
    assert_eq!(server.request("POST", "/chargers", spec()).await?.0, 400);
    assert_eq!(
        server
            .request("POST", "/sites/missing/chargers", spec())
            .await?
            .0,
        404
    );
    let (status, ids) = server
        .request("POST", "/sites/SIM-A/chargers", spec())
        .await?;
    assert_eq!(status, 201);
    assert_eq!(serde_json::from_str::<Value>(&ids)?, json!(["SIM-A-CP001"]));
    let (_, list) = server
        .request("GET", "/chargers?site_id=SIM-A", Value::Null)
        .await?;
    assert_eq!(serde_json::from_str::<Value>(&list)?[0]["site_id"], "SIM-A");
    let (_, list) = server
        .request("GET", "/sites/SIM-B/chargers", Value::Null)
        .await?;
    assert_eq!(serde_json::from_str::<Value>(&list)?, json!([]));
    assert_eq!(
        server
            .request("GET", "/chargers?site_id=missing", Value::Null)
            .await?
            .0,
        404
    );
    assert_eq!(
        server
            .request(
                "PATCH",
                "/chargers/SIM-A-CP001",
                json!({"vendor":"changed"})
            )
            .await?
            .0,
        409
    );
    assert_eq!(
        server
            .request("POST", "/chargers/SIM-A-CP001/stop", Value::Null)
            .await?
            .0,
        204
    );
    assert_eq!(
        server
            .request(
                "PATCH",
                "/chargers/SIM-A-CP001",
                json!({"csms_url":"wss://unsupported"})
            )
            .await?
            .0,
        400
    );
    assert_eq!(server.request("PATCH", "/chargers/SIM-A-CP001", json!({"vendor":"changed","connectors":2,"heartbeat_interval":100,"csms_url":"ws://127.0.0.1:2/other"})).await?.0, 204);
    assert_eq!(
        server
            .request("PATCH", "/chargers/SIM-A-CP001", json!({"site_id":"SIM-B"}))
            .await?
            .0,
        422
    );
    assert_eq!(
        server
            .request("PATCH", "/sites/SIM-A", json!({"id":"renamed"}))
            .await?
            .0,
        422
    );
    assert_eq!(
        server
            .request("PATCH", "/sites/SIM-A", json!({"name":"板橋"}))
            .await?
            .0,
        204
    );
    let (_, detail) = server
        .request("GET", "/chargers/SIM-A-CP001", Value::Null)
        .await?;
    let detail: Value = serde_json::from_str(&detail)?;
    assert_eq!(detail["runtime"], "stopped");
    assert_eq!(detail["configured_connectors"], 2);
    assert_eq!(detail["url"], "ws://127.0.0.1:2/other/SIM-A-CP001");
    let (_, sites) = server.request("GET", "/sites", Value::Null).await?;
    let sites: Value = serde_json::from_str(&sites)?;
    assert!(sites[0]["total_power_kw"].is_null());
    assert_eq!(sites[0]["stopped_count"], 1);
    assert_eq!(sites[0]["name"], "板橋");
    for id in ["SIM-A", "SIM-B"] {
        assert_eq!(
            server
                .request("DELETE", &format!("/sites/{id}"), Value::Null)
                .await?
                .0,
            204
        );
    }
    assert!(server.simulator.chargers().is_empty());
    server.simulator.shutdown().await;
    Ok(())
}

/// MS-02、14、15：舊設定的平面 API 保留，動態新增不寫回原設定。
#[tokio::test]
async fn legacy_flat_api_and_config_remain_usable() -> TestResult {
    let text = include_str!("../station.example.toml");
    let server = Server::start(Config::parse(text)?).await?;
    assert_eq!(server.request("POST", "/chargers", spec()).await?.0, 201);
    assert_eq!(server.simulator.chargers().len(), 3);
    assert_eq!(
        server
            .request("POST", "/sites/TW-SIM-ST001/stop", Value::Null)
            .await?
            .0,
        200
    );
    assert!(
        server
            .simulator
            .chargers()
            .iter()
            .all(|c| !c.handle.is_running())
    );
    server.simulator.shutdown().await;
    let restarted = Simulator::start(Config::parse(text)?).await?;
    assert_eq!(restarted.chargers().len(), 2);
    restarted.shutdown().await;
    Ok(())
}
