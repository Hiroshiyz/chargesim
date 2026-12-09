//! MS 驗收：管理、跨站隔離、資源回收與全服務額度。
mod common;
use chargesim::charger::actor::ChargerCommand;
use chargesim::config::{ChargerGroup, Config, Station as SiteConfig};
use chargesim::supervisor::{
    ChargerPatch, ManagementError, Operation, RuntimeState, Simulator, SitePatch,
};
use common::{FakeCsms, TestResult};
use futures_util::StreamExt;
use std::sync::Arc;
use std::time::Duration;
use tokio::net::TcpListener;
use tokio::time::timeout;
use tokio_tungstenite::tungstenite::Message;

fn site(id: &str) -> SiteConfig {
    SiteConfig {
        id: id.into(),
        name: id.into(),
        description: String::new(),
        heartbeat_interval: 300,
        chargers: Vec::new(),
    }
}

fn spec(count: usize) -> ChargerGroup {
    let config = Config::parse(include_str!("../station.example.toml")).unwrap();
    let mut group = config.sites[0].chargers[0].clone();
    group.count = count;
    group
}

async fn service() -> Result<(FakeCsms, Arc<Simulator>), Box<dyn std::error::Error>> {
    let listener = TcpListener::bind("127.0.0.1:0").await?;
    let config = Config::parse(&format!(
        r#"
        sites = []
        [simulation]
        seed = 42
        csms_url = "ws://{}/ocpp"
        ramp_up_per_second = 1000
    "#,
        listener.local_addr()?
    ))?;
    let simulator = Simulator::start(config).await?;
    simulator.create_site(site("SIM-A")).await?;
    simulator.create_site(site("SIM-B")).await?;
    Ok((FakeCsms(listener), simulator))
}

/// MS-01、02、05、07、15：CRUD、原子編輯、停止後保留設定、重新 Boot。
#[tokio::test]
async fn sites_and_chargers_can_be_managed_independently() -> TestResult {
    let (csms, sim) = service().await?;
    let before = sim.sites()[0].created_at.clone();
    sim.update_site(
        "SIM-A",
        SitePatch {
            name: Some("板橋".into()),
            description: Some("測試站".into()),
        },
    )
    .await?;
    assert_eq!(sim.sites()[0].name, "板橋");
    assert_eq!(sim.sites()[0].created_at, before);
    assert!(matches!(
        sim.create_site(site("SIM-A")).await,
        Err(ManagementError::DuplicateSite)
    ));
    assert!(matches!(
        sim.add(None, spec(1)).await,
        Err(ManagementError::SiteRequired)
    ));
    assert!(matches!(
        sim.add(Some("missing"), spec(1)).await,
        Err(ManagementError::UnknownSite)
    ));
    let ids = sim.add(Some("SIM-A"), spec(1)).await?;
    let id = &ids[0];
    let mut peer = csms.accept(Some("ocpp1.6")).await?;
    peer.register().await?;
    let stale_handle = sim.find(id).unwrap().handle;
    assert!(matches!(
        sim.update_charger(id, ChargerPatch::default()).await,
        Err(ManagementError::MustStop)
    ));
    sim.operate(id, Operation::Stop).await?;
    assert_eq!(sim.find(id).unwrap().runtime_state(), RuntimeState::Stopped);
    assert!(!stale_handle.is_running());
    assert!(stale_handle.send(ChargerCommand::Plug(1)).await.is_err());
    assert!(matches!(
        timeout(Duration::from_secs(2), peer.socket.next()).await?,
        Some(Ok(Message::Close(_)))
    ));
    let bad = ChargerPatch {
        vendor: Some("changed".into()),
        max_power_kw: Some(-1.0),
        ..Default::default()
    };
    assert!(sim.update_charger(id, bad).await.is_err());
    assert_eq!(sim.find(id).unwrap().spec.vendor, "ChargeSim");
    sim.update_charger(
        id,
        ChargerPatch {
            vendor: Some("NewVendor".into()),
            ..Default::default()
        },
    )
    .await?;
    sim.operate(id, Operation::Start).await?;
    let mut restarted = csms.accept(Some("ocpp1.6")).await?;
    let boot = restarted.answer("BootNotification", serde_json::json!({"status":"Accepted", "currentTime":"2026-12-09T00:00:00Z", "interval":300})).await?;
    assert_eq!(boot["chargePointVendor"], "NewVendor");
    assert!(!stale_handle.is_running(), "舊 handle 不得控制新 Runtime");
    sim.remove_site("SIM-A").await?;
    assert_eq!(sim.sites().len(), 1);
    assert!(sim.chargers().is_empty());
    sim.shutdown().await;
    assert!(matches!(
        sim.create_site(site("SIM-C")).await,
        Err(ManagementError::Closing)
    ));
    Ok(())
}

/// MS-03、04、06、08、13：同站及跨站隔離，保留 handle 時刪站仍回收。
#[tokio::test]
async fn cross_site_connections_and_batch_commands_are_isolated() -> TestResult {
    let (csms, sim) = service().await?;
    sim.add(Some("SIM-A"), spec(2)).await?;
    sim.add(Some("SIM-B"), spec(1)).await?;
    let mut peers = Vec::new();
    for _ in 0..3 {
        peers.push(csms.accept(Some("ocpp1.6")).await?);
    }
    peers.sort_by(|a, b| a.path.cmp(&b.path));
    for peer in &mut peers {
        peer.register().await?;
    }
    assert_eq!(
        peers.iter().map(|p| p.path.as_str()).collect::<Vec<_>>(),
        [
            "/ocpp/SIM-A-CP001",
            "/ocpp/SIM-A-CP002",
            "/ocpp/SIM-B-CP001"
        ]
    );
    let handles: Vec<_> = sim.chargers().iter().map(|c| c.handle.clone()).collect();
    sim.send("SIM-A-CP001", ChargerCommand::Fault).await?;
    assert_eq!(
        handles[1].snapshot().status,
        chargesim::ocpp::status_notification::ChargePointStatus::Available
    );
    assert!(
        sim.batch("SIM-A", Operation::Disconnect)
            .await?
            .iter()
            .all(|r| r.success)
    );
    sim.send("SIM-B-CP001", ChargerCommand::Plug(1)).await?;
    peers[2].expect_status("Preparing").await?;
    assert!(handles[2].snapshot().connected);
    sim.remove_site("SIM-A").await?;
    assert!(!handles[0].is_running());
    assert!(!handles[1].is_running());
    assert!(handles[2].is_running());
    let historical = sim.log.filtered(Some("SIM-A"), None, 200);
    assert!(!historical.is_empty());
    assert!(historical.iter().all(|entry| entry.site_id == "SIM-A"));
    assert!(
        sim.log
            .filtered(Some("SIM-A"), Some("SIM-B-CP001"), 200)
            .is_empty()
    );
    sim.shutdown().await;
    assert!(handles.iter().all(|h| !h.is_running()));
    Ok(())
}

/// MS-06、07：停止樁的批次連線失敗不隱藏其他樁成功。
#[tokio::test]
async fn batch_returns_partial_failures_and_can_restart_stopped_devices() -> TestResult {
    let (_csms, sim) = service().await?;
    let ids = sim.add(Some("SIM-A"), spec(2)).await?;
    sim.operate(&ids[0], Operation::Stop).await?;
    let result = sim.batch("SIM-A", Operation::Disconnect).await?;
    assert_eq!(result.iter().filter(|r| r.success).count(), 1);
    assert_eq!(result.iter().filter(|r| r.error.is_some()).count(), 1);
    assert!(
        sim.batch("SIM-A", Operation::Stop)
            .await?
            .iter()
            .all(|r| r.success)
    );
    assert!(
        sim.batch("SIM-A", Operation::Start)
            .await?
            .iter()
            .all(|r| r.success)
    );
    assert!(
        sim.chargers()
            .iter()
            .all(|c| c.runtime_state() == RuntimeState::Running)
    );
    sim.shutdown().await;
    Ok(())
}

/// MS-09、10：並行建樁不能超額、失敗的整組不部分建立；刪站與新增序列化。
#[tokio::test(start_paused = true)]
async fn concurrent_management_preserves_capacity_and_reclaims_identities() -> TestResult {
    let (_csms, sim) = service().await?;
    let (a, b) = tokio::join!(
        sim.add(Some("SIM-A"), spec(30)),
        sim.add(Some("SIM-B"), spec(30))
    );
    assert_eq!(usize::from(a.is_ok()) + usize::from(b.is_ok()), 1);
    assert_eq!(sim.chargers().len(), 30);
    let occupied = sim.chargers()[0].site_id.clone();
    sim.batch(&occupied, Operation::Stop).await?;
    assert!(matches!(
        sim.add(Some(&occupied), spec(21)).await,
        Err(ManagementError::Full)
    ));
    let first = sim.chargers()[0].clone();
    sim.remove(&first.id).await?;
    let ids = sim.add(Some(&occupied), spec(1)).await?;
    assert_eq!(ids[0], first.id);
    assert!(!first.handle.is_running());
    let (deleted, added) = tokio::join!(
        sim.remove_site(&occupied),
        sim.add(Some(&occupied), spec(1))
    );
    deleted?;
    if added.is_ok() {
        assert!(!sim.sites().iter().any(|s| s.id == occupied));
    }
    assert!(!sim.chargers().iter().any(|c| c.site_id == occupied));
    sim.shutdown().await;
    Ok(())
}

/// MS-09：呼叫端取消已接收的管理操作，不留下部分新增或孤兒設備。
#[tokio::test(start_paused = true)]
async fn cancelled_caller_does_not_cancel_accepted_mutation() -> TestResult {
    let (_csms, sim) = service().await?;
    let task_sim = sim.clone();
    let caller = tokio::spawn(async move { task_sim.add(Some("SIM-A"), spec(5)).await });
    while sim.chargers().is_empty() {
        tokio::task::yield_now().await;
    }
    caller.abort();
    let _ = caller.await;
    // 刪站會排在已接收的新增之後；不可能在刪除後又生出設備。
    sim.remove_site("SIM-A").await?;
    assert!(sim.chargers().is_empty());
    sim.shutdown().await;
    Ok(())
}
