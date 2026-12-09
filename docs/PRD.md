# PRD：Rust OCPP 1.6J 充電樁模擬器（chargesim）

本文件定義充電樁模擬器的產品需求與已確定決策。協定細節見 [OCPP 規則](OCPP_RULES.md)，執行架構見 [ARCHITECTURE](ARCHITECTURE.md)，架構決策見 [docs/adr/](adr/)，逐 action 規格見 [features/](features/README.md)。

章節編號固定；新增內容附加在既有章節內，避免既有引用失效。

**多場站調整已於 2026-12-09 核准**：單一 Simulator Service 管理多個 Site。需求、相容性、API／UI 與驗收追蹤見 [多場站管理](features/MULTI_SITE_MANAGEMENT.md)，決策見 [ADR-0003](adr/0003-multi-site-simulator-service.md)。交易、MeterValues、ChargingProfile 仍依原功能進度，不因管理架構完成而宣告支援。

## 1. 專案概觀

用 Rust 實作 OCPP 1.6J 充電樁模擬器，扮演充電樁韌體的通訊層：產生多支虛擬樁、模擬車輛插槍、授權、充電與結束，連線到 Central System（CSMS）。

```text
chargesim（一個 process = 多個 Site，各有獨立 Charger） ──OCPP 1.6J / WebSocket──▶ CSMS
```

- 一個 Simulator process 管理多個 Site，每站可有多樁或暫時沒有設備；共用一組 API、網頁介面與 Tokio runtime。舊單站設定仍有效。Site 只作邏輯分組，不執行站級電力調度。見 [ADR-0003](adr/0003-multi-site-simulator-service.md)。
- 每支充電樁彼此獨立，不共享可變狀態，也不在模擬器內做跨樁業務協調；跨樁的業務限制由 CSMS 判斷。
- 開發與驗證先接公司現有的 CSMS 測試環境；該環境的行為視為正確，可用來確認模擬器的 OCPP 行為。

## 2. 已確定的決策

以下決策不再提出替代方案，除非維護者主動詢問。

| 主題 | 決策 |
| --- | --- |
| 語言 | Rust（edition 2024） |
| 協定 | OCPP 1.6J（JSON over WebSocket），subprotocol `ocpp1.6`；支援 `ws://` 與 `wss://`，先實作 `ws://`（認證方式待確認，見 §7） |
| 範圍 | 一個 process 管理多個 Site，服務總上限 50 支（[ADR-0003](adr/0003-multi-site-simulator-service.md)） |
| 樁執行模型 | 每樁獨立狀態／IO future，以 Channel 溝通；目前在一個 Tokio task 內 join（[ADR-0003](adr/0003-multi-site-simulator-service.md)） |
| 跨樁限制 | 同一 idTag 同時充電等跨樁限制交由 CSMS 判斷；模擬器把非 Accepted 的 idTagInfo（含 `ConcurrentTx`）視為授權失敗 |
| 車輛模擬 | 插槍與所有車輛行為只在模擬器內 |
| AutoCharge | idTag = `VID:` + 車輛 MAC（例：`VID:001A2B3C4D5E`），已與 eMSP 確認 |
| 啟動方式 | AutoCharge、RFID、App（RemoteStartTransaction）三種 |
| 卡號池 | 只使用 eMSP 測試帳號的卡號（tokens.csv），不自行產生卡號 |
| 測試環境 | 不可清空資料庫；模擬樁上限 50 支 |
| 資料區隔 | 模擬物件使用 party_id `SIM`、ID 前綴 `SIM` |
| Eichrecht | 模擬簽章電表值（OCMF，ECDSA secp256r1） |
| 設定檔 | TOML |
| UI | CLI、網頁控制台（[Simulator Console](features/SIMULATOR_CONSOLE.md)）、Ratatui 終端機介面 |
| OCPP 實作 | 訊息層用 serde 自行實作，不使用現成 OCPP crate |

## 3. 模擬器規格

### 3.1 設定檔

多站已實作範例見 [`simulator.example.toml`](../simulator.example.toml)：使用 `[[sites]]` 與 `[[sites.chargers]]`，可設定名稱、描述，並允許空站。不得與舊 `station` 混用。所有站與全服務 50 支上限在建立任何連線前驗證。

以下保留舊單站完整目標格式。目前已支援的欄位見 [`station.example.toml`](../station.example.toml)；尚未實作的欄位會被視為未知欄位而拒絕，隨里程碑加入。

```toml
[simulation]
seed = 42                        # 固定亂數，結果可重現
csms_url = "ws://csms-test.example.com/ocpp"   # ws／wss 與認證組合待確認，見 §7
ramp_up_per_second = 5
state_file = "sim-state.json"    # 電表讀數、未結束交易、樁私鑰

[api]
listen = "127.0.0.1:8090"      # 網頁介面與控制 API

[token_pool]
path = "tokens.csv"

[station]
party_id = "SIM"
country_code = "TW"
id = "TW-SIM-ST001"
name = "模擬板橋站"
coordinates = { lat = 25.0136, lng = 121.4627 }
heartbeat_interval = 300         # Accepted 的 interval 不是正數時使用；否則以 CSMS 為準
meter_value_interval = 60

# 每組規格相同的樁寫一段，可混搭 AC 與 DC
[[station.chargers]]
kind = "AC"
count = 1
connectors = 1
connector_type = "IEC_62196_T1"
max_power_kw = 7
vendor = "ChargeSim"             # BootNotification 的廠牌與型號，各 20 字元以內
model = "AC-7"

[[station.chargers]]
kind = "DC"
count = 1
connectors = 2
connector_type = "IEC_62196_T1_COMBO"
max_power_kw = 180
vendor = "ChargeSim"
model = "DC-180"

[station.behavior]
utilization = 0.4
session_minutes = [20, 60]
fault_rate = 0.01

[station.behavior.start_mode]
autocharge = 0.5
rfid = 0.3
app = 0.2
```

tokens.csv：

```csv
id_tag,type,vehicle_mac,battery_kwh
VID:001A2B3C4D5E,autocharge,00:1A:2B:3C:4D:5E,75
SIM0000000001,rfid,,60
APP-SIM-0001,app,,82
```

- ID 規則：Charge Point ID = `{site_id}-CP{三位數}`（舊 station.id 即 site_id），例：`TW-SIM-ST001-CP003`；編號依設定順序跨組連續；Connector ID 從 1 開始。同一份設定檔永遠產生相同 ID。
- 卡號池在啟動時載入為唯讀資料；每支樁依 seed 自行挑選卡號，不向其他樁借用或鎖定。不同樁可能抽到相同 idTag，是否允許同時充電由 CSMS 回覆決定。
- 設定驗證失敗時，程式在建立任何連線前結束並指出錯誤欄位。

### 3.2 OCPP 訊息

樁主動送出：BootNotification、Heartbeat、StatusNotification、Authorize、StartTransaction、MeterValues、StopTransaction。

樁需回應：RemoteStartTransaction、RemoteStopTransaction、Reset、ChangeAvailability、UnlockConnector、GetConfiguration、ChangeConfiguration、TriggerMessage。未支援的 action 回 CALLERROR `NotImplemented`。

- 每則 CALL 等待 CALLRESULT／CALLERROR，逾時 30 秒；同一支樁同時只送一則 CALL。
- MeterValues 至少包含 `Energy.Active.Import.Register`（Wh，遞增）、`Power.Active.Import`（W）、`SoC`（%）。
- 斷線以指數退避重連：1s、2s、4s…，上限 60s，加 jitter（隨機縮短最多 20%）。收到 CSMS 的訊息後，下次斷線重新從 1s 開始。
- BootNotification 逾時、收到 CALLERROR、回覆不合法、等待中斷線，或 Pending／Rejected 的 interval 不是正數時，固定等 60 秒再重試，不限次數。
- 已 Accepted 的樁只是重連時不重送 BootNotification，只補送有變化或未確認的 StatusNotification。

### 3.3 槍口狀態機（OCPP 1.6）

| 轉換 | 觸發 |
| --- | --- |
| Available → Preparing | 插槍 |
| Preparing → Charging | 授權成功 + StartTransaction |
| Charging ↔ SuspendedEV | 接近滿電時偶發 |
| Charging → Finishing | StopTransaction（Local／Remote／EVDisconnected） |
| Finishing → Available | 拔槍 |
| 任何狀態 → Faulted → Available | 故障與排除 |
| Available／Preparing／Finishing → Unavailable | ChangeAvailability `Inoperative`，立即套用 |
| Unavailable → Available | ChangeAvailability `Operative`，未插槍 |
| Unavailable → Preparing | ChangeAvailability `Operative`，車輛仍插著槍；視同重新插槍，依啟動方式重新開始流程 |
| Unavailable → Faulted → Unavailable | 停用期間故障與排除；排除後回到 Unavailable，不回 Available |

- 整樁故障（緊急停止）同時影響 connector 0 與每支槍，只能整樁排除；單槍故障只影響該槍。排除後回到 Available，視同車輛已離開。
- 用 Rust enum 表示，不合法的轉換在型別或 `match` 層被擋下。

#### 可用性（Availability）

每個 connector 除了狀態之外，還有一個可用性設定：`Operative` 或 `Inoperative`。可用性由 ChangeAvailability 改變，影響狀態轉換。

| 情境 | 回覆 | 行為 |
| --- | --- | --- |
| 已是要求的可用性 | `Accepted` | 不改變狀態，不送 StatusNotification |
| 沒有交易，且未送出 StartTransaction | `Accepted` | 立即套用，送 StatusNotification |
| Preparing 中等待授權或 RemoteStart | `Accepted` | 中止本次啟動流程，之後才到的 Authorize Accepted 或 RemoteStart 不得啟動交易 |
| 交易進行中，或 StartTransaction 已送出尚未回覆 | `Scheduled` | 不終止交易；交易結束後原本會回到 Available 的轉換改為進入 Unavailable |
| Scheduled 期間收到新的 ChangeAvailability | 依新命令判斷 | 以最後一次命令為準，覆蓋尚未套用的設定 |
| Faulted 時收到 | `Accepted` | 記錄可用性，維持 Faulted；故障排除後依可用性進入 Available 或 Unavailable |
| `connectorId = 0` | 有任一槍在交易中回 `Scheduled`，否則 `Accepted` | 套用到整支樁的每個 connector；閒置的槍立即套用，交易中的槍等交易結束。整樁可用性另以 connector 0 的 StatusNotification 回報 |
| connectorId 不存在或為負數 | `Rejected` | 不改變任何狀態 |

- 可用性寫入 state_file，重啟與重連後沿用（OCPP 1.6 要求可用性在重啟後保留，須核對原文）。
- Unavailable 的 connector 不得開始新交易：RemoteStartTransaction 指定該槍時回 `Rejected`；TUI／API 對該槍的插槍命令回錯誤，模擬車輛行為也不選用該槍。

### 3.4 三種啟動流程

| 方式 | 流程 |
| --- | --- |
| AutoCharge | 插槍 → Preparing → Authorize(`VID:`+MAC) → Accepted → StartTransaction |
| RFID | 插槍 → Preparing → Authorize(卡號) → Accepted → StartTransaction |
| App | 插槍 → Preparing → 等 CSMS 的 RemoteStartTransaction → StartTransaction |

- 授權被拒（任何非 Accepted 的 idTagInfo，含 `ConcurrentTx`）：維持 Preparing，2 分鐘後拔槍。
- App 模式 5 分鐘內沒收到 RemoteStartTransaction：拔槍。

### 3.5 Eichrecht 簽章電表值（M3.5）

- 每支樁一組 ECDSA secp256r1 金鑰，私鑰存 state_file，重啟沿用。
- 交易開始與結束產生 OCMF：`OCMF|{資料 JSON}|{"SD":"<簽章 hex>","SA":"ECDSA-secp256r1-SHA256"}`。
- 以 sampledValue 送出，`format = SignedData`，context 為 `Transaction.Begin`／`Transaction.End`，放在 MeterValues 與 StopTransaction 的 `transactionData`。
- `chargesim keys export` 匯出公鑰清單。
- 可設定故意送出錯誤簽章，用來測試 CSMS 驗章。

### 3.6 測試環境限制（必須遵守）

- 重複執行不得產生重複資料：已存在的樁直接 Boot，不新建。
- 電表讀數寫入 state_file，重啟後接續遞增，不歸零。
- 啟動時對上次未結束的交易補送 StopTransaction（reason = Reboot）。
- Ctrl+C 時先結束所有進行中交易，再關閉連線。
- 全服務預設上限 50 支樁（含停止的設備），ramp-up 由服務統一限制；大規模壓測只在獨立環境進行。
- 模擬器不刪除 CSMS 的資料。控制台的「刪除」只移除執行中的模擬樁，不寫回設定檔。

### 3.7 介面

CLI：

```bash
chargesim run --config station.toml
chargesim run --config station.toml --speed 10
chargesim tui --config station.toml
chargesim keys export
chargesim report --last
```

- Ratatui TUI：上方場站資訊、左側樁列表、右側槍口狀態、下方事件 log；鍵盤 `p` 插槍、`u` 拔槍、`f` 故障、`d` 斷線、`q` 離開。
- 控制 REST API（:8090）：Site CRUD、站級批次 Runtime／連線操作、指定站建樁、查詢／編輯／移除樁、Runtime 啟停、插拔槍、故障與 OCPP 訊息紀錄。路徑見 [多場站管理](features/MULTI_SITE_MANAGEMENT.md) §6。
- 網頁介面：`GET /` 顯示工程測試控制台，使用同一組 REST API，規格見 [Simulator Console](features/SIMULATOR_CONSOLE.md)。API 沒有登入機制，預設只監聽本機。
- 多站共用 `[api] listen`；只有另外部署多個服務時才需要不同 port。
- Runtime stop 與模擬斷線不同：stop 回收設備 task，保留設定及最後快照；start 重新建立 Session 並 Boot。僅停止後可修改規格／CSMS URL／Heartbeat 預設；ID 和 site_id 不可就地更改。動態變更不寫回 TOML，無資料庫遷移。
- Site 統計區分 Runtime、WebSocket、OCPP 註冊；總功率只來自真實量測，目前回 null。不得按 Site 自動限流或分配功率。

#### 時間加速（`--speed`）

`--speed N` 只加速**模擬時間**，不改變 OCPP 協定時間。N 必須 ≥ 1，預設 1。

| 類別 | 是否加速 | 項目 |
| --- | --- | --- |
| 模擬時間 | 加速 N 倍 | 車輛插槍間隔、`session_minutes`、充電電量與 SoC 增長、故障發生、授權被拒後 2 分鐘拔槍、App 模式 5 分鐘等待 |
| 協定時間 | 不加速 | Heartbeat interval、MeterValues 取樣間隔、30 秒 CALL 逾時、BootNotification 重試 interval、重連退避、交易訊息重試、ramp-up 速率 |
| OCPP timestamp | 不加速 | 一律使用真實 UTC 時間，讓 CSMS 能以自己的時鐘驗證 |

- 理由：協定時間由 CSMS 指定或約束，加速會造成訊息洪泛或誤判逾時；只加速車輛與充電行為，就能縮短一次完整交易所需的真實時間。
- 後果：N > 1 時，兩筆 MeterValues 之間的 Wh 增量是真實時間對應量的 N 倍。`Power.Active.Import` 回報模擬功率（不超過 `max_power_kw`），不從 timestamp 反推；CSMS 若用 Wh 差與 timestamp 計算功率，會得到 N 倍的值。功率上限檢查使用模擬時間計算。
- Eichrecht OCMF 的時間欄位同樣使用真實 UTC 時間。

### 3.8 程式結構與套件

目標結構（現況與對照見 [ARCHITECTURE](ARCHITECTURE.md)）：

```text
src/
├── main.rs      # CLI（clap）
├── supervisor.rs # Simulator 管理入口與單站相容 facade
├── supervisor/   # 單一管理佇列、Site／Charger metadata、Runtime 回收
├── config.rs    # TOML 解析與驗證
├── tokens.rs    # 卡號池（唯讀）
├── state.rs     # state_file
├── charger/     # 單支樁：狀態 Task、狀態機、交易、MeterValues
├── ocpp/        # OCPP 1.6J 訊息型別、CALL／RESULT 配對
├── transport/   # 單支樁的 WebSocket IO Task
├── vehicle.rs   # 車輛模型
├── signing.rs   # OCMF 與 ECDSA 簽章
├── clock.rs     # 可加速時鐘
├── api.rs       # 控制 API（axum）
├── tui/         # ratatui
└── metrics.rs
tests/
```

套件：tokio、tokio-tungstenite、futures-util、serde、serde_json、toml、clap、ratatui、crossterm、axum、thiserror、anyhow、tracing、tracing-subscriber、rand、rand_chacha、p256、chrono、metrics、metrics-exporter-prometheus。新增清單外的 crate 需先說明理由並取得同意。

執行模型：每支樁由狀態處理唯一擁有設備狀態，IO 處理擁有 WebSocket，兩者以 Channel 溝通，目前在一個 Tokio task 內 join；外部（CLI、TUI、REST API）透過 Channel 送 `ChargerCommand` 或快照查詢。理由見 [ADR-0003](adr/0003-multi-site-simulator-service.md)。

## 4. 範圍外

- CSMS（CPO 後台）、OCPI 介面與 eMSP 串接：不在本專案目前範圍。
- 跨樁、跨場站的業務協調（例如同一 idTag 同時充電的限制）：由 CSMS 負責。
- OCPP 2.0.1／2.1、Security Profile 3、OCPP 1.6 Security Whitepaper 的擴充 action。

## 5. 工程慣例

程式規範見 [CODING_STANDARDS](CODING_STANDARDS.md)，測試策略見 [TESTING](TESTING.md)。`cargo fmt`、`cargo clippy -- -D warnings` 與測試必須通過。

## 6. 里程碑

| 階段 | 內容 | 驗收 |
| --- | --- | --- |
| M1 | 單樁連線：Boot → Heartbeat → StatusNotification | 現有 CSMS 看到樁上線 |
| M2 | 單樁完整充電 | 交易度數正確 |
| M3 | TOML 設定、單場站多樁、卡號池、三種啟動方式 | 10～50 支樁同時運作，互不影響 |
| M3.5 | Eichrecht 簽章電表值 | CSMS 能驗章 |
| M4 | CLI、Ratatui、控制 API、回應遠端指令 | 可從 TUI 與 API 操作 |
| M5 | 規模、時間加速、指標（壓測環境） | 第二階段 |
| M6 | 故障情境 | 第二階段 |

## 7. 待確認事項

遇到相關實作時先提醒維護者確認，不自行假設。

| 主題 | 問題 | 影響 |
| --- | --- | --- |
| 連線認證 | 測試 CSMS 是否需要 Basic Auth？目前尚未實作；`wss://` 需選定 TLS 套件 | 連線、設定 |
| 卡號來源 | eMSP 測試卡號以匯出檔案或 API 取得？ | tokens.csv 格式、M3 |
| Eichrecht 公鑰 | 公鑰登錄在 CSMS、eMSP 或兩邊？`keys export` 輸出格式 | M3.5 |
| state_file | 檔案結構、寫入頻率、原子寫入、壞檔處理；由誰寫入（單一寫入 Task 或每樁分檔） | 持久化、M3 |
| 多場站持久化 | state_file 實作時，需按全域 Charger ID 保存；動態 metadata 是否保存另案決定 | M3／M4 |
| 交易訊息重試 | Start／Stop／交易 MeterValues 的重試次數與間隔（OCPP `TransactionMessageAttempts`／`TransactionMessageRetryInterval` 預設值） | M2、恢復 |
| 關閉期限 | Ctrl+C 後 CSMS 不回覆時最多等待多久 | 關閉流程 |
