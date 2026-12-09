//! 以本機假 CSMS 驗證 M1：連線、註冊、狀態通知、重連與關閉。
mod common;
use chargesim::charger::actor::{ChargerCommand, ChargerHandle};
use chargesim::supervisor::{AddError, Station};
use common::{FakeCsms, TestResult};
use futures_util::StreamExt;
use std::time::Duration;
use tokio::time::timeout;
use tokio_tungstenite::tungstenite::Message;
const LIMIT: Duration = Duration::from_secs(10);

fn handle(station: &Station, index: usize) -> ChargerHandle {
    station.chargers()[index].handle.clone()
}

/// CL-01、BN-01、BN-09、SN-01、CL-05：上線、插槍、斷線期間拔槍、重連補送、關閉。
#[tokio::test]
async fn charger_registers_reconnects_and_shuts_down() -> TestResult {
    let (csms, station) = FakeCsms::with_station(1).await?;
    let charger = handle(&station, 0);
    let mut peer = csms.accept(Some("ocpp1.6")).await?;
    assert_eq!(peer.path, "/ocpp/SIM-CP001");
    peer.register().await?;

    charger.send(ChargerCommand::Plug(1)).await?;
    peer.expect_status("Preparing").await?;
    assert!(charger.send(ChargerCommand::Plug(1)).await.is_err());

    charger.send(ChargerCommand::Disconnect).await?;
    while timeout(LIMIT, peer.socket.next())
        .await?
        .is_some_and(|message| message.is_ok())
    {}
    charger.send(ChargerCommand::Unplug(1)).await?;
    let early = timeout(Duration::from_millis(1500), csms.0.accept()).await;
    assert!(early.is_err(), "恢復網路前不可重連");
    charger.send(ChargerCommand::Connect).await?;
    let mut peer = csms.accept(Some("ocpp1.6")).await?;
    // 第一筆就是狀態通知，證明沒有重送 BootNotification。
    peer.expect_status("Available").await?;

    drop(charger);
    station.shutdown().await;
    let closed = timeout(LIMIT, peer.socket.next()).await?;
    assert!(matches!(closed, Some(Ok(Message::Close(_)))), "{closed:?}");
    Ok(())
}

/// CL-01：CSMS 沒有同意 ocpp1.6 時不送任何訊息，之後重新連線。
#[tokio::test]
async fn missing_subprotocol_is_not_used() -> TestResult {
    let (csms, station) = FakeCsms::with_station(1).await?;
    // 樁可能在假 CSMS 完成握手前就關閉連線，因此這裡的握手成功或失敗都可以。
    if let Ok(mut peer) = csms.accept(None).await {
        let message = timeout(LIMIT, peer.socket.next()).await?;
        assert!(
            !matches!(message, Some(Ok(Message::Text(_)))),
            "{message:?}"
        );
    }
    csms.accept(Some("ocpp1.6")).await?.register().await?;
    station.shutdown().await;
    Ok(())
}

/// CL-03、BN-08：一支樁斷線與故障時，另一支樁照常運作。
#[tokio::test]
async fn chargers_are_isolated() -> TestResult {
    let (csms, station) = FakeCsms::with_station(2).await?;
    let mut peers = [
        csms.accept(Some("ocpp1.6")).await?,
        csms.accept(Some("ocpp1.6")).await?,
    ];
    peers.sort_by(|a, b| a.path.cmp(&b.path));
    let [first, mut second] = peers;
    second.register().await?;
    drop(first);

    handle(&station, 0).send(ChargerCommand::Fault).await?;
    handle(&station, 1).send(ChargerCommand::Plug(1)).await?;
    second.expect_status("Preparing").await?;
    assert!(handle(&station, 1).snapshot().connected);
    station.shutdown().await;
    Ok(())
}

/// 刪除後斷線，再新增時沿用空出的編號；超過上限時不新增。
#[tokio::test]
async fn chargers_can_be_removed_and_added() -> TestResult {
    let (csms, station) = FakeCsms::with_station(2).await?;
    let mut spec = station.chargers()[0].spec.clone();
    let mut first = csms.accept(Some("ocpp1.6")).await?;
    let _second = csms.accept(Some("ocpp1.6")).await?;
    assert_eq!(first.path, "/ocpp/SIM-CP001");

    assert!(station.remove("SIM-CP001").await);
    assert!(!station.remove("SIM-CP001").await);
    while timeout(LIMIT, first.socket.next())
        .await?
        .is_some_and(|message| message.is_ok())
    {}

    spec.count = 2;
    assert_eq!(station.add(&spec).await?, ["SIM-CP001", "SIM-CP003"]);
    spec.count = 48;
    assert!(matches!(station.add(&spec).await, Err(AddError::Full)));
    assert_eq!(station.chargers().len(), 3);
    station.shutdown().await;
    Ok(())
}
