use super::*;
use serde_json::json;

const OTHER_CONNECTION: u64 = 99;

/// 用手動推進的時間驅動 [`Session`]。
struct Bench {
    session: Session,
    now: Now,
    connection: u64,
}

impl Bench {
    /// 建立單槍樁並連上線。
    fn online() -> Self {
        let now = Now::read();
        let profile = Profile {
            vendor: "TestVendor".to_owned(),
            model: "TestModel".to_owned(),
            connectors: 1,
            default_heartbeat: Duration::from_secs(300),
        };
        let mut session = Session::new(profile, now);
        assert!(session.poll_send(now).is_none(), "離線時不可送出");
        session.on_connected(1, now);
        Self {
            session,
            now,
            connection: 1,
        }
    }

    /// 已註冊（Heartbeat 60 秒）且初始狀態都已通知。
    fn registered() -> Self {
        let mut bench = Self::online();
        bench.boot("Accepted", 60);
        bench.drain_statuses();
        bench
    }

    fn advance(&mut self, seconds: u64) {
        self.now.mono += Duration::from_secs(seconds);
        self.session.on_tick(self.now);
    }

    fn send(&mut self) -> Option<(String, String, Value)> {
        let text = self.session.poll_send(self.now)?;
        match parse_ocpp_message(&text) {
            Ok(OcppMessage::Call {
                message_id,
                action,
                payload,
            }) => Some((message_id, action, Value::Object(payload))),
            other => panic!("預期 CALL：{other:?}"),
        }
    }

    /// 取出下一筆 CALL，確認 action 後回傳 ID 與 payload。
    fn expect(&mut self, action: &str) -> (String, Value) {
        match self.send() {
            Some((id, sent, payload)) if sent == action => (id, payload),
            other => panic!("預期 {action}：{other:?}"),
        }
    }

    fn receive(&mut self, frame: &Value) -> Option<String> {
        self.session
            .on_text(self.connection, &frame.to_string(), self.now)
    }

    fn boot(&mut self, status: &str, interval: i64) {
        let (id, _) = self.expect("BootNotification");
        self.receive(&json!([3, id, boot_response(status, interval)]));
    }

    fn drain_statuses(&mut self) -> Vec<(i64, String)> {
        let mut sent = Vec::new();
        while let Some((id, action, payload)) = self.send() {
            assert_eq!(action, "StatusNotification");
            let connector = payload["connectorId"].as_i64().unwrap_or(-1);
            let status = payload["status"].as_str().unwrap_or_default();
            sent.push((connector, status.to_owned()));
            self.receive(&json!([3, id, {}]));
        }
        sent
    }

    fn reconnect(&mut self) {
        self.session.on_disconnected(self.connection, self.now);
        self.connection += 1;
        self.session.on_connected(self.connection, self.now);
    }
}

fn boot_response(status: &str, interval: i64) -> Value {
    json!({"status": status, "currentTime": "2026-12-04T00:00:00Z", "interval": interval})
}

fn status(connector: i64, status: &str) -> (i64, String) {
    (connector, status.to_owned())
}

/// BN-01、BN-02、SN-01、HB-01
#[test]
fn accepted_boot_reports_statuses_then_heartbeats() {
    let mut bench = Bench::online();
    let (id, payload) = bench.expect("BootNotification");
    assert_eq!(
        payload,
        json!({"chargePointVendor": "TestVendor", "chargePointModel": "TestModel"})
    );
    assert!(bench.send().is_none(), "註冊結果前不可送其他請求");
    bench.receive(&json!([3, id, boot_response("Accepted", 60)]));

    assert_eq!(
        bench.drain_statuses(),
        [status(0, "Available"), status(1, "Available")]
    );
    bench.advance(59);
    assert!(bench.send().is_none());
    bench.advance(1);
    bench.expect("Heartbeat");
}

/// BN-03、BN-04：依 CSMS 的 interval 重試，等待期間不送請求。
#[test]
fn pending_and_rejected_wait_for_interval() {
    for result in ["Pending", "Rejected"] {
        let mut bench = Bench::online();
        bench.boot(result, 20);
        bench.advance(10);
        bench.reconnect();
        bench.advance(9);
        assert!(bench.send().is_none(), "{result}：重連不可縮短等待");
        bench.advance(1);
        bench.expect("BootNotification");
    }
}

/// BN-03、BN-04、OP-04
#[test]
fn inbound_call_is_answered_unless_rejected() {
    let call = json!([2, "cs-1", "GetConfiguration", {}]);
    let mut pending = Bench::online();
    pending.boot("Pending", 20);
    assert_eq!(
        pending.receive(&call).as_deref(),
        Some(r#"[4,"cs-1","NotImplemented","",{}]"#)
    );

    let mut rejected = Bench::online();
    rejected.boot("Rejected", 20);
    assert_eq!(rejected.receive(&call), None);
}

/// BN-05：interval 不是正數時固定等 60 秒。
#[test]
fn non_positive_interval_falls_back_to_sixty_seconds() {
    for interval in [0, -5] {
        let mut bench = Bench::online();
        bench.boot("Rejected", interval);
        bench.advance(59);
        assert!(bench.send().is_none());
        bench.advance(1);
        bench.expect("BootNotification");
    }
}

/// BN-02 邊界：Accepted 但 interval 為 0 時使用設定檔的 Heartbeat 間隔；極大值不溢位。
#[test]
fn accepted_interval_edge_values() {
    let mut bench = Bench::online();
    bench.boot("Accepted", 0);
    bench.drain_statuses();
    bench.advance(299);
    assert!(bench.send().is_none());
    bench.advance(1);
    bench.expect("Heartbeat");

    let mut bench = Bench::online();
    bench.boot("Accepted", i64::MAX);
    assert_eq!(bench.session.registration(), Registration::Accepted);
}

/// BN-06、OP-02、HB-03
#[test]
fn unmatched_or_invalid_replies_do_not_register() {
    let mut bench = Bench::online();
    let (id, _) = bench.expect("BootNotification");
    let accepted = boot_response("Accepted", 60);
    bench.receive(&json!([3, "wrong-id", accepted]));
    let frame = json!([3, id, accepted]).to_string();
    bench.session.on_text(OTHER_CONNECTION, &frame, bench.now);
    assert_eq!(bench.session.registration(), Registration::Unregistered);

    bench.receive(&json!([3, id, {"status": "Maybe"}]));
    bench.receive(&json!([3, id, accepted]));
    assert_eq!(bench.session.registration(), Registration::Unregistered);
    bench.advance(60);
    bench.expect("BootNotification");
}

/// BN-07、OP-05：CALLERROR、逾時、斷線都在 60 秒後重試，遲到的回覆無效。
#[test]
fn failed_boot_retries_after_sixty_seconds() {
    let failures: [fn(&mut Bench, &str); 3] = [
        |bench, id| {
            bench.receive(&json!([4, id, "InternalError", "", {}]));
        },
        |bench, _| bench.advance(30),
        |bench, _| bench.reconnect(),
    ];
    for fail in failures {
        let mut bench = Bench::online();
        let (id, _) = bench.expect("BootNotification");
        fail(&mut bench, &id);
        bench.receive(&json!([3, id, boot_response("Accepted", 60)]));
        assert_eq!(bench.session.registration(), Registration::Unregistered);
        bench.advance(59);
        assert!(bench.send().is_none());
        bench.advance(1);
        bench.expect("BootNotification");
    }
}

/// BN-09：已註冊的樁重連後不重送 Boot，只補送有變的狀態。
#[test]
fn reconnect_skips_boot_and_reports_only_changes() -> Result<(), CommandError> {
    let mut bench = Bench::registered();
    bench.reconnect();
    assert!(bench.send().is_none());

    bench.session.on_disconnected(bench.connection, bench.now);
    bench.session.apply(1, ConnectorEvent::Plug, bench.now)?;
    assert!(bench.send().is_none());
    bench.reconnect();
    assert_eq!(bench.drain_statuses(), [status(1, "Preparing")]);
    Ok(())
}

/// 斷線時還沒收到確認的狀態通知，重連後要補送。
#[test]
fn unconfirmed_status_is_resent_after_reconnect() -> Result<(), CommandError> {
    let mut bench = Bench::registered();
    bench.session.apply(1, ConnectorEvent::Plug, bench.now)?;
    bench.expect("StatusNotification");
    bench.reconnect();
    assert_eq!(bench.drain_statuses(), [status(1, "Preparing")]);
    Ok(())
}

/// OP-03、HB-02：同時只有一筆 CALL；逾時後才推進。
#[test]
fn only_one_call_is_outstanding() -> Result<(), CommandError> {
    let mut bench = Bench::registered();
    bench.advance(60);
    bench.expect("Heartbeat");
    bench.session.apply(1, ConnectorEvent::Plug, bench.now)?;
    bench.advance(29);
    assert!(bench.send().is_none());
    assert!(bench.receive(&json!([2, "cs-1", "Reset", {}])).is_some());
    bench.advance(1);
    bench.expect("StatusNotification");
    Ok(())
}

/// SN-02、SN-03：整樁故障與排除會通知 connector 0 與每支槍。
#[test]
fn fault_covers_whole_charger() -> Result<(), CommandError> {
    let mut bench = Bench::registered();
    bench.session.apply(1, ConnectorEvent::Plug, bench.now)?;
    bench.session.apply_all(ConnectorEvent::Fault, bench.now)?;
    let (id, payload) = bench.expect("StatusNotification");
    assert_eq!(payload["errorCode"], "OtherError");
    bench.receive(&json!([3, id, {}]));
    assert_eq!(bench.drain_statuses(), [status(1, "Faulted")]);

    bench
        .session
        .apply_all(ConnectorEvent::ClearFault, bench.now)?;
    assert_eq!(
        bench.drain_statuses(),
        [status(0, "Available"), status(1, "Available")]
    );
    Ok(())
}

/// SN-02、SN-03：單槍故障不影響整樁；之後仍可緊急停止，且只能整樁排除。
#[test]
fn connector_fault_is_separate_from_charger_fault() -> Result<(), CommandError> {
    let mut bench = Bench::registered();
    bench.session.apply(1, ConnectorEvent::Fault, bench.now)?;
    assert_eq!(bench.drain_statuses(), [status(1, "Faulted")]);
    bench.session.apply_all(ConnectorEvent::Fault, bench.now)?;
    assert_eq!(bench.drain_statuses(), [status(0, "Faulted")]);

    let clear = ConnectorEvent::ClearFault;
    assert!(bench.session.apply(1, clear, bench.now).is_err());
    bench.session.apply_all(clear, bench.now)?;
    bench.session.apply(1, ConnectorEvent::Fault, bench.now)?;
    bench.session.apply(1, clear, bench.now)
}

/// SN-03
#[test]
fn unknown_connectors_are_rejected() {
    let mut bench = Bench::registered();
    for id in [0, 2] {
        assert_eq!(
            bench.session.apply(id, ConnectorEvent::Plug, bench.now),
            Err(CommandError::UnknownConnector(id))
        );
    }
}
