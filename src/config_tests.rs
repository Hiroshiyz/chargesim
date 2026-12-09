use super::*;

const EXAMPLE: &str = include_str!("../station.example.toml");

#[test]
fn example_mixes_ac_and_dc() -> Result<(), ConfigError> {
    let config = Config::parse(EXAMPLE)?;
    let kinds: Vec<_> = config.sites[0].chargers.iter().map(|g| g.kind).collect();
    assert_eq!(kinds, [PowerKind::Ac, PowerKind::Dc]);
    Ok(())
}

/// BN-10：不合法的設定在連線前就被擋下，並指出欄位。
#[test]
fn invalid_values_name_the_field() {
    let cases = [
        ("ws://", "wss://", "simulation.csms_url"),
        (
            "ramp_up_per_second = 5",
            "ramp_up_per_second = 0",
            "simulation.ramp_up_per_second",
        ),
        ("TW-SIM-ST001", "TW/SIM", "station.id"),
        (
            "heartbeat_interval = 300",
            "heartbeat_interval = 0",
            "station.heartbeat_interval",
        ),
        ("count = 1", "count = 26", "station.chargers"),
        (
            "connectors = 2",
            "connectors = 0",
            "station.chargers.connectors",
        ),
        (
            "\"ChargeSim\"",
            "\"123456789012345678901\"",
            "station.chargers.vendor",
        ),
    ];
    for (from, to, expected) in cases {
        let text = EXAMPLE.replace(from, to);
        assert_ne!(text, EXAMPLE, "範例缺少 {from}");
        match Config::parse(&text) {
            Err(ConfigError::Invalid { field, .. }) => assert_eq!(field, expected),
            other => panic!("{expected}: {other:?}"),
        }
    }
}

#[test]
fn unknown_fields_are_rejected() {
    let text = EXAMPLE.replace("seed = 42", "seed = 42\nsead = 1");
    assert!(matches!(Config::parse(&text), Err(ConfigError::Parse(_))));
}

/// MS-01、02、10：新格式、空服務／空站、重複 ID、混用及總上限。
#[test]
fn multiple_sites_validate_before_starting_any_device() -> Result<(), ConfigError> {
    let example = include_str!("../simulator.example.toml");
    let config = Config::parse(example)?;
    assert_eq!(config.sites.len(), 2);
    assert_eq!(config.sites[0].chargers[0].count, 2);
    let empty = "sites = []\n[simulation]\nseed=42\ncsms_url='ws://localhost:9000/ocpp'\nramp_up_per_second=5\n";
    assert!(Config::parse(empty)?.sites.is_empty());
    let empty_site = format!("{empty}[[station]]\nid='SIM'\n");
    assert!(Config::parse(&empty_site).is_err());
    assert!(Config::parse(&example.replace("TW-SIM-ST002", "TW-SIM-ST001")).is_err());
    assert!(
        Config::parse(&format!(
            "{}\n[[sites]]\nid='SIM-B'\nheartbeat_interval=300",
            EXAMPLE
        ))
        .is_err()
    );
    let invalid = example
        .replace("count = 2", "count = 30")
        .replace("count = 1", "count = 30");
    assert!(Config::parse(&invalid).is_err());
    let invalid = example.replace("name = \"模擬台北站\"", "name = \"模擬台北站\"\nunknown=1");
    assert!(Config::parse(&invalid).is_err());
    let invalid = example.replace(
        "heartbeat_interval = 300\n\n[[sites.chargers]]\nkind = \"DC\"",
        "heartbeat_interval = 0\n\n[[sites.chargers]]\nkind = \"DC\"",
    );
    assert!(
        Config::parse(&invalid)
            .unwrap_err()
            .to_string()
            .contains("TW-SIM-ST002")
    );
    let empty = example.split("[[sites.chargers]]").next().unwrap();
    assert!(Config::parse(empty)?.sites[0].chargers.is_empty());
    Ok(())
}
