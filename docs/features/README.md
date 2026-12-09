# OCPP 1.6J 功能索引與實作盤點

盤點日期：2026-12-07。範圍為本 repository 的 Charger Simulator；以 [PRD](../PRD.md) §3、§6 與目前 `src/ocpp/` 為依據。這裡的「已實作」只描述程式證據，文件本身不代表功能完成或產品規則已核准。

## 如何使用

先讀 [共同契約](OCPP_PROTOCOL.md)，再讀個別 action 文件。每份文件列出目前進度、訊息契約、流程、驗收與待決事項。驗收案例是後續實作的目標，不能視為現有測試已通過。

- **模型已實作／流程未實作**：已有 payload 型別、Serde 驗證及測試；尚無網路與狀態整合。
- **未實作／PRD 必要**：PRD 明列本期要支援，已補功能規格草案。
- **未實作／相容性補充**：補齊 OCPP 1.6 的 action 清單；啟用範圍與優先序仍待確認，不自動擴大本期需求。
- 所有「待決事項」只阻擋依賴該決定的實作分支。PRD 已確定的選項直接沿用。

CP = Charge Point；CS = Central System（本專案的 CSMS）；方向表示 CALL 發起方，回覆走反方向。

## 目前程式證據

| 元件 | 已有能力 | 尚缺能力 |
| --- | --- | --- |
| `src/ocpp/` | 訊框編解碼、四個 action 的模型與驗證 | 其餘 action 模型 |
| `src/charger/` | 註冊、CALL 排程與配對、Heartbeat、狀態通知、每樁狀態 Task | 授權、交易、CSMS 指令（目前一律回 NotImplemented） |
| `src/transport/` | `ws://` 連線、子協定檢查、退避重連 | `wss://`、Basic Auth、閒置偵測 |
| `src/config.rs`、`src/supervisor.rs` | 相容單／多站 TOML、Site 管理、多樁啟停與回收 | 卡號池、行為模擬、state_file |
| `src/api.rs`、`web/` | 控制 API、網頁控制台、OCPP 訊息紀錄（`src/ocpp_log.rs`） | 刷卡、充電數值 |

測試證據：各模組的 unit tests、`tests/ocpp_protocol.rs`，以及使用本機假 CSMS 的 `tests/charger_online.rs`。

## 全部 28 個標準 action

下列為 OCPP 1.6 的六個 Feature Profiles，與認證方案的證書分類分開看待。DataTransfer 可由雙方發起，這裡只計算一次。

| Profile | Action／規格 | CALL 方向 | 狀態與本期範圍 |
| --- | --- | --- | --- |
| Core | [BootNotification](BOOT_NOTIFICATION.md) | CP → CS | 流程已實作（M1）；PRD 必要 |
| Core | [Heartbeat](HEARTBEAT.md) | CP → CS | 流程已實作（M1）；PRD 必要 |
| Core | [StatusNotification](STATUS_NOTIFICATION.md) | CP → CS | 流程已實作（M1）；PRD 必要 |
| Core | [Authorize](AUTHORIZE.md) | CP → CS | 模型已實作／流程未實作；PRD 必要 |
| Core | [StartTransaction](START_TRANSACTION.md) | CP → CS | 未實作／PRD 必要 |
| Core | [MeterValues](METER_VALUES.md) | CP → CS | 未實作／PRD 必要 |
| Core | [StopTransaction](STOP_TRANSACTION.md) | CP → CS | 未實作／PRD 必要 |
| Core | [RemoteStartTransaction](REMOTE_START_TRANSACTION.md) | CS → CP | 未實作／PRD 必要 |
| Core | [RemoteStopTransaction](REMOTE_STOP_TRANSACTION.md) | CS → CP | 未實作／PRD 必要 |
| Core | [Reset](RESET.md) | CS → CP | 未實作／PRD 必要 |
| Core | [ChangeAvailability](CHANGE_AVAILABILITY.md) | CS → CP | 未實作／PRD 必要 |
| Core | [UnlockConnector](UNLOCK_CONNECTOR.md) | CS → CP | 未實作／PRD 必要 |
| Core | [GetConfiguration](GET_CONFIGURATION.md) | CS → CP | 未實作／PRD 必要 |
| Core | [ChangeConfiguration](CHANGE_CONFIGURATION.md) | CS → CP | 未實作／PRD 必要 |
| Core | [ClearCache](CLEAR_CACHE.md) | CS → CP | 未實作／相容性補充 |
| Core | [DataTransfer](DATA_TRANSFER.md) | 雙向 | 未實作／相容性補充 |
| Firmware Management | [GetDiagnostics](GET_DIAGNOSTICS.md) | CS → CP | 未實作／相容性補充 |
| Firmware Management | [DiagnosticsStatusNotification](DIAGNOSTICS_STATUS_NOTIFICATION.md) | CP → CS | 未實作／相容性補充 |
| Firmware Management | [UpdateFirmware](UPDATE_FIRMWARE.md) | CS → CP | 未實作／相容性補充 |
| Firmware Management | [FirmwareStatusNotification](FIRMWARE_STATUS_NOTIFICATION.md) | CP → CS | 未實作／相容性補充 |
| Local Auth List Management | [GetLocalListVersion](GET_LOCAL_LIST_VERSION.md) | CS → CP | 未實作／相容性補充 |
| Local Auth List Management | [SendLocalList](SEND_LOCAL_LIST.md) | CS → CP | 未實作／相容性補充 |
| Reservation | [ReserveNow](RESERVE_NOW.md) | CS → CP | 未實作／相容性補充 |
| Reservation | [CancelReservation](CANCEL_RESERVATION.md) | CS → CP | 未實作／相容性補充 |
| Smart Charging | [SetChargingProfile](SET_CHARGING_PROFILE.md) | CS → CP | 未實作／相容性補充 |
| Smart Charging | [ClearChargingProfile](CLEAR_CHARGING_PROFILE.md) | CS → CP | 未實作／相容性補充 |
| Smart Charging | [GetCompositeSchedule](GET_COMPOSITE_SCHEDULE.md) | CS → CP | 未實作／相容性補充 |
| Remote Trigger | [TriggerMessage](TRIGGER_MESSAGE.md) | CS → CP | 未實作／PRD 必要 |

補齊清單不等於宣告支援所有 Profile。`SupportedFeatureProfiles` 只能列出真正完成的能力；只做一個 action 或模型不足以宣告整個 Profile。

## 跨 action 功能與建議順序

管理介面的儀表板、場站樹、OCPP Live Console 與設定 Drawer 見 [Simulator Console](SIMULATOR_CONSOLE.md)，不擴大 OCPP action 支援範圍。

管理架構見 [多場站管理](MULTI_SITE_MANAGEMENT.md)（Accepted，2026-12-09）與 [ADR-0003](../adr/0003-multi-site-simulator-service.md)。Site CRUD、Runtime 操作與 UI 已實作；MS-01～MS-15 的實際覆蓋與後續量測／交易限制見該文件 §11，不增加 OCPP action 支援範圍。

| 順序 | 功能 | 完成條件 |
| --- | --- | --- |
| 1／M1 | [共同協定](OCPP_PROTOCOL.md)、[連線與生命週期](CONNECTION_LIFECYCLE.md)、Boot、Heartbeat、Status | 本機 CSMS 對端可觀察完整上線流程，兩樁狀態互不影響 |
| 2／M2 | Authorize、Start、MeterValues、Stop、兩種 RemoteTransaction | 三種啟動方式與交易電量正確，CALL Accepted 與交易完成分開追蹤 |
| 3／M3 | 多 connector、設定、[持久化與恢復](TRANSACTION_RECOVERY.md) | 10～50 樁、重連及重啟不污染別樁交易 |
| 4／M3.5 | [Eichrecht／OCMF](SIGNED_METER_VALUES.md) | 開始／結束資料能由既有 CSMS 驗章 |
| 5／M4 | Reset、Availability、Unlock、Configuration、Trigger | 由真實入口驅動，對應狀態與回覆可驗收 |
| 待排期 | 其餘相容性 action | 維護者決定啟用 Profile 與模擬範圍後，逐份實作 |

這是依 PRD 里程碑整理的建議開發依賴；CLI、TUI、REST 不在這份 OCPP action 清單內；CSMS 與 OCPI 不在本專案範圍（PRD §4）。OCPP 2.0.1／2.1 與 OCPP 1.6 Security Whitepaper 擴充 action 也不混入基礎 28 項。

## 來源與核對限制

- 專案產品決策：[PRD.md](../PRD.md)；架構：[ARCHITECTURE.md](../ARCHITECTURE.md)；協定政策：[OCPP_RULES.md](../OCPP_RULES.md)。
- 外部規範入口：[OCA OCPP 規格、JSON schema、勘誤](https://openchargealliance.org/download-ocpp/)。實作時須以取得的 OCPP 1.6 schema 與適用勘誤核對完整欄位限制。本次未下載完整官方規格套件，不宣稱已完成逐條符合性審查。
- 本目錄的欄位表是實作範圍摘要；既有模型的限制以程式與測試為盤點證據。尚未實作項目是規格草案，不能作為 OCA 認證或已通過驗收的證明。
