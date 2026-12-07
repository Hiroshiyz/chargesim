use serde::de::{self, Deserialize, Deserializer, Visitor};
use std::fmt;

pub mod actor;
pub mod connector;
pub mod session;
mod wire;

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum ChargeStatus {
    Available,
    Preparing,
    Charging,
    Finishing,
    Faulted,
}
struct ChargeStatusVisitor;
pub struct Charger {
    id: String,
    status: ChargeStatus,
    meter_wh: u64,
    max_power_kw: f64,
}
impl Charger {
    pub fn new(id: String, status: ChargeStatus, max_power_kw: f64) -> Self {
        Self {
            id,
            status,
            meter_wh: 0,
            max_power_kw,
        }
    }
    fn can_transition(from: ChargeStatus, to: ChargeStatus) -> bool {
        matches!(
            (from, to),
            (ChargeStatus::Available, ChargeStatus::Preparing)
                | (ChargeStatus::Preparing, ChargeStatus::Charging)
                | (ChargeStatus::Charging, ChargeStatus::Finishing)
                | (ChargeStatus::Finishing, ChargeStatus::Available)
                | (ChargeStatus::Faulted, ChargeStatus::Available)
                | (ChargeStatus::Available, ChargeStatus::Faulted)
                | (ChargeStatus::Preparing, ChargeStatus::Faulted)
                | (ChargeStatus::Charging, ChargeStatus::Faulted)
                | (ChargeStatus::Finishing, ChargeStatus::Faulted)
        )
    }
    // wh: 這段時間「想要」送的電能；seconds: 經過的秒數
    // 功率 = 電能 / 時間，超過最大功率時，只送出上限允許的電能

    fn validate_power(power: f64, max_power: f64) -> Result<(), String> {
        if power > max_power {
            Err(format!("Power {} exceeds max power {}", power, max_power))
        } else {
            Ok(())
        }
    }
}

pub trait StatusReporter {
    fn add_energy(&mut self, wh: u64, seconds: u64) -> Result<(), String>;
    fn transition_status(&mut self, new_status: ChargeStatus);
    fn print_status(&self);
}

impl StatusReporter for Charger {
    fn add_energy(&mut self, wh: u64, seconds: u64) -> Result<(), String> {
        let valid_statuses = ChargeStatus::Charging;
        if self.status != valid_statuses {
            return Err(String::from(
                "Cannot add energy when charger is not in Charging status",
            ));
        }

        if seconds == 0 {
            return Err(String::from("Seconds is zero, cannot calculate power"));
        }

        let hours = seconds as f64 / 3600.0;
        let requested_kw = (wh as f64 / 1000.0) / hours;

        let actual_wh = match Self::validate_power(requested_kw, self.max_power_kw) {
            Ok(()) => wh,
            Err(message) => {
                println!("Warning: {message}, limited to max power");
                (self.max_power_kw * 1000.0 * hours) as u64
            }
        };
        self.meter_wh += actual_wh;
        Ok(())
    }
    //讓充電樁可以判斷狀態是否轉換或維持
    fn transition_status(&mut self, new_status: ChargeStatus) {
        if Self::can_transition(self.status, new_status) {
            self.status = new_status;
        }
    }

    fn print_status(&self) {
        println!(" Charger ID: {:?}", self.id);
        println!(" Status: {:?}", self.status);
        println!(" Meter Wh: {:?}", self.meter_wh);
    }
}
impl<'de> Visitor<'de> for ChargeStatusVisitor {
    // TODO 1:
    type Value = ChargeStatus;
    // 指定 Associated Type Value

    fn expecting(&self, formatter: &mut fmt::Formatter) -> fmt::Result {
        write!(formatter, "a valid OCPP charge status")
    }

    fn visit_str<E>(self, value: &str) -> Result<Self::Value, E>
    where
        E: de::Error,
    {
        match value {
            "Available" => Ok(ChargeStatus::Available),
            "Preparing" => Ok(ChargeStatus::Preparing),
            "Charging" => Ok(ChargeStatus::Charging),
            "Finishing" => Ok(ChargeStatus::Finishing),
            "Faulted" => Ok(ChargeStatus::Faulted),
            _ => Err(E::custom(format!("Unknown charge status: {value}"))),
        }
    }
}

impl<'de> Deserialize<'de> for ChargeStatus {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: Deserializer<'de>,
    {
        deserializer.deserialize_str(ChargeStatusVisitor)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn deserializes_known_charge_status() -> Result<(), serde_json::Error> {
        let status: ChargeStatus = serde_json::from_str("\"Charging\"")?;
        assert_eq!(status, ChargeStatus::Charging);
        Ok(())
    }

    #[test]
    fn rejects_unknown_charge_status() {
        let result = serde_json::from_str::<ChargeStatus>("\"Unavailable\"");
        assert!(result.is_err());
    }

    #[test]
    fn rejects_non_string_charge_status() {
        let result = serde_json::from_str::<ChargeStatus>("1");
        assert!(result.is_err());
    }

    #[test]
    fn transition_follows_allowed_table() {
        let mut charger = Charger::new(String::from("SIM-CP001"), ChargeStatus::Available, 7.0);
        charger.transition_status(ChargeStatus::Charging);
        assert_eq!(charger.status, ChargeStatus::Available);

        charger.transition_status(ChargeStatus::Preparing);
        assert_eq!(charger.status, ChargeStatus::Preparing);
    }
}
