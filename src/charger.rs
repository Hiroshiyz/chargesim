#[derive(Debug, Clone, Copy, PartialEq)]
pub enum ChargeStatus {
    Available,
    Preparing,
    Charging,
    Finishing,
    Faulted,
}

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
        match (from, to) {
            (ChargeStatus::Available, ChargeStatus::Preparing) => true,
            (ChargeStatus::Preparing, ChargeStatus::Charging) => true,
            (ChargeStatus::Charging, ChargeStatus::Finishing) => true,
            (ChargeStatus::Finishing, ChargeStatus::Available) => true,
            (ChargeStatus::Faulted, ChargeStatus::Available) => true,
            (ChargeStatus::Available, ChargeStatus::Faulted) => true,
            (ChargeStatus::Preparing, ChargeStatus::Faulted) => true,
            (ChargeStatus::Charging, ChargeStatus::Faulted) => true,
            (ChargeStatus::Finishing, ChargeStatus::Faulted) => true,
            _ => false,
        }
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
    fn transition_status(&mut self, new_status: ChargeStatus) -> () {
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
