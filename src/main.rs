mod charger;
use chargesim::ocpp::boot_notification::{BootNotificationResponse, RegistrationStatus};
use chargesim::ocpp::parser::parse_ocpp_response;
fn main() {
    let response_json = r#"
    [
        3,
        "boot-001",
        {
            "status": "Accepted",
            "currentTime": "2026-11-23T03:00:00Z",
            "interval": 300
        }
    ]
    "#;

    match parse_ocpp_response::<BootNotificationResponse>(response_json, "boot-001") {
        Ok(response) => {
            println!("伺服器時間: {}", response.current_time.as_str());
            println!("Interval: {} 秒", response.interval);

            match response.status {
                RegistrationStatus::Accepted => {
                    println!("成功註冊");
                }
                RegistrationStatus::Pending => {
                    println!("等待重試");
                }
                RegistrationStatus::Rejected => {
                    println!("拒絕註冊");
                }
            }
        }

        Err(error) => {
            println!("解析失敗: {error}");
            println!("Debug: {error:?}");
        }
    }
}
