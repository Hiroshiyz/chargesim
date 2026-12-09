# Charger Simulator — 多場站管理

狀態：Accepted（維護者於 2026-12-09 確認實作）。實作追蹤日期：2026-12-09。

本文件是 [PRD](../PRD.md) 的已核准多場站管理規格，現行架構決策統一記錄於 [ADR-0003](../adr/0003-multi-site-simulator-service.md)。§2 說明目前元件分工，§11 記錄實作與驗收證據。既有 OCPP 業務規則仍依原 PRD 與逐 action 規格；未完成的交易／量測功能不視為本次已支援。

## 1. 調整目的與範圍

單一 Simulator Service 同時管理多個虛擬 Site，每個 Site 包含多支獨立 Charger，每支 Charger 有一個以上 Connector。減少每站部署服務的成本，提供 CSMS 多場站設備測試環境。

```text
Simulator Service（一個 process、一個 Tokio runtime、一組管理 API）
├── Site A
│   ├── Charger A-CP001 → Connector 1、2 → 獨立 OCPP WebSocket
│   └── Charger A-CP002 → Connector 1    → 獨立 OCPP WebSocket
└── Site B
    └── Charger B-CP001 → Connector 1、2 → 獨立 OCPP WebSocket
```

Site 是邏輯分組與管理邊界。不同 Charger 不共享可變設備狀態，不要求每個 Site、Charger 各自部署或建立 runtime。

## 2. 現行元件分工

| 元件 | 責任 |
| --- | --- |
| `Simulator`／`supervisor/manager.rs` | 服務入口與單一管理佇列，管理 Site、設備設定、全服務額度與 Runtime 生命週期 |
| `supervisor::Station` | 舊單站 Rust 入口的相容 facade，委派相同管理流程 |
| `config::Config` | 將單站與多站 TOML 正規化為 sites，啟動前驗證所有設定 |
| `actor::Actor`／`Session` | 每樁獨立設備狀態、註冊、CALL 配對、Heartbeat 與 Connector 控制 |
| `transport` | 每樁獨立 WebSocket IO、連線世代及退避重連 |
| `api`／`web` | Site／Charger 管理、批次操作、狀態統計及 OCPP log |
| `supervisor/runtime.rs` | 明確關閉、逾時取消與 JoinHandle 回收，不依賴外部 Handle 消失 |
| 交易與量測 | 完整交易、MeterValues、ChargingProfile 與雙槍均流尚未整合，維持後續每樁獨立性要求 |
| 持久化 | 動態管理資料只存記憶體，不寫回 TOML；state_file 尚未實作 |

專案規範位於根目錄 `.AGENT.md`（內容標題為 AGENTS.md）。

## 3. 資料模型與識別

產品稱 Site，既有 Rust `Station` 可保留，以減少命名重構。API 採 snake_case。

| 物件 | 欄位／責任 | 核准規則 |
| --- | --- | --- |
| Simulator | Site 清單、共用設定、服務額度與 log | 不擁有各樁的可變設備／交易狀態 |
| Site | `id`、`name`、`description`、`created_at`、`updated_at` | `id` 全服務唯一、建立後不可修改；時間以 UTC RFC 3339 表示 |
| Site | `heartbeat_interval`、Charger 清單 | Heartbeat 只作建樁預設，各樁之後仍遵循自己的 CSMS 回覆 |
| Charger | 既有欄位加 `site_id` | `site_id` 對應 Site.id；不在本次提供跨站搬移 |
| Charger | `id`／OCPP Identity | 沿用 `{site_id}-CP{三位數}`，站內連續編號；相同設定重啟產生相同 ID |
| Connector | 既有 connectorId | 每樁從 1 起；0 沿用整樁語意 |

- Site ID 沿用現有 station.id 字元限制；重複 ID、未知 site_id 必須拒絕。
- 舊設定缺少名稱時以 id 顯示，描述為空字串。時間由服務建立／更新 metadata 時產生，不用 CSMS 校正後的協定時鐘。
- 無持久化時，created_at／updated_at 只代表本次載入的記憶體物件時間；更新設備心跳不應改變場站 metadata 的 updated_at。
- 最小版本不允許就地修改 Charger ID／OCPP Identity；若需要自訂 Identity，另行確認欄位、衝突檢查與既有 CSMS 身分相容性。

## 4. 責任邊界與獨立性

每支 Charger 各自擁有設備狀態、Connector、註冊、pending CALL、Heartbeat、WebSocket、連線世代及重連狀態；交易、MeterValues、ChargingProfile 實作後也維持同樣的每樁擁有權。

同一樁故障或斷線不得改變其他樁狀態。共用 Tokio runtime、管理清單與觀測 log 不代表共享設備狀態。唯讀設定和卡號池沿用既有共享方式。

Site 不處理契約容量、站級總功率限制、跨樁負載平衡、功率分配、尖離峰調度、電費或計費。這些策略由 CSMS／外部能源管理系統負責。Simulator 只執行已支援、適用於個別樁的 OCPP 指令。

保留既有單樁功率限制與電量計算；未來的雙槍均流、Power／Meter Engine 與 ChargingProfile 仍按各自規格開發，本次不新增演算法。

Site 總功率只能由後端加總各樁實際輸出快照，不可使用額定功率代替。尚未提供量測時回 `null`、介面顯示「尚未提供」；部分量測缺漏時不得顯示為完整總功率。此值只供觀察，不回饋限制設備。

Site 分組只存在 Simulator 管理層，不會自動在 CSMS 建立場站；CSMS 仍依各樁 OCPP Identity 識別設備，其場站對應由 CSMS 管理。

## 5. 設定與相容性方案

新增 `[[sites]]`、`[[sites.chargers]]`，維持 `[simulation]`、`[api]` 在服務層。以下格式已支援，完整可執行範例為 `simulator.example.toml`。

```toml
[simulation]
seed = 42
csms_url = "ws://127.0.0.1:9000/ocpp"
ramp_up_per_second = 5

[api]
listen = "127.0.0.1:8090"

[[sites]]
id = "TW-SIM-ST001"
name = "模擬板橋站"
description = "AC 測試"
heartbeat_interval = 300

[[sites.chargers]]
kind = "AC"
count = 2
connectors = 1
connector_type = "IEC_62196_T1"
max_power_kw = 7
vendor = "ChargeSim"
model = "AC-7"

[[sites]]
id = "TW-SIM-ST002"
name = "模擬台北站"
description = "先建立空站，再由介面新增設備"
heartbeat_interval = 300
chargers = []
```

- 舊 `station.example.toml`、CLI `run --config` 及舊樁 ID 維持有效；不強迫改檔。禁止同時出現 station 與 sites，未知欄位仍拒絕。
- 舊格式維持原本至少一支樁的驗證；新格式允許空 Site／空服務，以支援由管理介面建立。
- 啟動前一次驗證所有站與設備，再建立任何 OCPP 連線；任一站不合法則整份設定失敗，錯誤含站與欄位位置。
- 50 支上限為全服務總數，包含停止的設備，避免多站繞過既有測試環境限制；不擴大為每站 50 支。
- ramp-up 由服務統一限制所有建樁／啟動操作，不為每站額外開同等額度。
- 舊單站 seed 行為保留；新多站 seed 必須固定、可重現，且同一站內不同樁錯開，不依程序的隨機 hash seed。
- 動態新增、編輯、刪除沿用記憶體有效、不寫回 TOML。state_file、資料庫、自動保存均另案處理。
- 每樁連線設定支援 CSMS base URL override，未設定則沿用 simulation.csms_url；維持現有 ws 與欄位驗證限制，不順帶加入 TLS／認證。

## 6. 管理 API 範圍

以下為已實作契約；既有樁命令與 connector 命令保留。成功與失敗狀態碼沿用目前 API 風格，新增不存在場站 404、資源衝突 409、業務驗證錯誤 400；JSON 型別或未知欄位沿用 axum 的 422。

| Method | Path | 用途 |
| --- | --- | --- |
| GET／POST | `/sites` | 查詢／建立場站 |
| GET／PATCH／DELETE | `/sites/{site_id}` | 詳情、改名稱／描述、刪站及所屬設備 |
| GET／POST | `/sites/{site_id}/chargers` | 查詢／在指定站建樁，建樁沿用 ChargerGroup |
| POST | `/sites/{site_id}/{command}` | `start`、`stop`、`connect`、`disconnect`，回逐樁結果 |
| GET | `/chargers?site_id=...` | 保留全域列表，選擇性篩站；回應增加 site_id |
| GET／DELETE | `/chargers/{id}` | 沿用全域唯一 ID 查詢／移除 |
| PATCH | `/chargers/{id}` | 設備參數與連線設定；限制與交易安全見 §8 |
| POST | `/chargers/{id}/{command}` | 保留故障／連線命令，新增 Runtime `start`、`stop` |
| GET | `/logs?site_id=...&charger=...` | 按站／樁篩選，兩者皆有時取交集 |

- 舊 `POST /chargers` body 不變；僅有一站時自動選該站，多站或零站時回明確錯誤，要求使用指定 Site 路徑，不默認第一站。
- 巢狀路徑建立必須檢查 Site 仍可接受工作，找不到站不可退回其他站。
- 批次操作先取得目標設備集合，各樁獨立執行，以有界並行和關閉期限避免一樁拖住整站；回傳各 ID 的結果及失敗原因，不假裝全部成功、不回滾已完成的樁命令。
- `connect` 是允許 IO 連線／重連；`disconnect` 是模擬網路中斷，仍保留狀態處理。`start`／`stop` 是 Runtime 的啟動／關閉，必須與充電交易啟停及 OCPP Reset 區分。
- Site 統計分別提供設備總數、Runtime 運行／停止／失敗數、WebSocket 已連線數、註冊 Accepted 數與故障數，避免把已連線誤認成已註冊。
- log 需在記錄時保留 site_id，讓刪除設備後仍可依來源站查詢；全服務沿用最近 1000 筆、查詢最多 200 筆，維持遮罩。跨站 message ID 相同不得互相配對。

## 7. 管理介面

保留既有原生 HTML／JavaScript、深色主題、500ms polling、響應式與輸入／焦點保護，不改前端框架。

- 增加場站列表與場站選擇：新增、編輯名稱／描述、刪除確認，顯示設備數、連線與註冊數、Runtime 狀態及可取得的實際總功率。
- 選站後顯示該站樁列表；建樁、複製、批次啟停／連斷線明確標示目標站。保留全服務檢視時必須顯示所屬站。
- 保留單樁詳情、Connector 控制、故障注入、OCPP log；增加設備編輯、連線設定、Runtime 啟停及站名。
- OCPP log 可按站與樁篩選；切換站時同步更新樁選項，不把其他站的舊結果覆蓋進來。
- 刪站確認需顯示將移除的設備數；刪除只影響 Simulator，操作途中顯示關閉中及逐樁失敗原因。
- 即時 MeterValues、交易、功率與 ChargingProfile 只在引擎具備真實快照時顯示；本次不產生假數值。

## 8. 生命週期與已核准規則

管理層持有各樁 JoinHandle，透過明確停止訊號關閉設備，不依賴所有外部 Handle clone 被丟棄。

實作保留明確的停止入口及 JoinHandle／取消能力，先標記停止中、拒絕新工作，再要求關閉並等待；等待 15 秒到期後強制取消並等待回收、回報非正常結果。不得在 `.await` 期間持有管理清單鎖，也不得只記 warning 就宣告回收完成。

刪站與建樁、批次 start 與 stop、刪除與查詢同時發生時，需透過管理層生命週期／額度預留檢查，防止刪除後又生成孤兒設備、超額建立或同一 Identity 同時存在兩條連線。釋放 ID 與額度應在舊 Runtime 確實退出之後。

| 規則 | 決定與影響 |
| --- | --- |
| 停止／重啟語意 | M1 stop 回收 Runtime、保留設備設定及最後快照並標示已停止；start 建立新的 Session，視為重新開機並 Boot。不能把這視為單純網路恢復 |
| 有交易時 stop／刪除／編輯 | 目前尚無交易流程；交易能力加入時，須先完成該功能規格的停止／保存流程，再允許破壞性重建。CSMS 不回覆時的期限與保存規則仍須確認，不能默默遺失交易 |
| 可編輯欄位 | 名稱／描述可即時改；Charger 規格、Heartbeat 預設與 URL 只在已停止且無待處理交易時修改；ID、site_id 不可就地改。設定驗證成功後才一次套用 |
| 額度與動態資料 | 全服務總上限 50、全服務 ramp-up、動態變更不持久化；未來若需保存再另訂格式與遷移 |

以上管理規則已隨本次提案核准。交易中的詳細停止與恢復規則，只阻擋依賴交易的分支，不要求本次補完所有 OCPP action。

## 9. 驗收與測試案例

以下為驗收目標；實際覆蓋與限制見 §11，測試註解引用 MS 編號。

| ID | 驗收條件 | 測試層／位置 |
| --- | --- | --- |
| MS-01 | 單一服務建立至少兩站，每站多樁；空站可建立、修改 metadata、刪除，時間欄位正確 | Unit + Integration，config／manager／API |
| MS-02 | 舊 TOML、CLI、樁 ID、單站舊 API 結果相容；混用格式、重複站 ID、未知欄位及不合法後站設定在連線前拒絕 | Unit + Integration |
| MS-03 | 各樁獨立 WS 路徑、子協定與 Boot；同站與跨站每樁 Identity 全域唯一 | Integration，本機假 CSMS |
| MS-04 | A 站某樁斷線、故障、Rejected、panic 時，其餘同站／跨站樁狀態與 Heartbeat 繼續；相同 message ID 不交叉配對 | Concurrency + Protocol |
| MS-05 | 指定站建立及查詢設備正確；跨站查詢不洩漏到錯誤列表，未知 site_id 回 404；多站舊 POST 不默選 | API Integration |
| MS-06 | 站級 connect／disconnect 只作用目標站；部分失敗仍返回每樁結果，其他站持續運作 | Integration + Concurrency |
| MS-07 | stop 後 Runtime／WS 回收、設定仍可查；start 恢復且沒有同 Identity 重複連線；設備修改限制與非法值驗證正確 | Integration + Concurrency |
| MS-08 | 刪樁／刪站時即使保留外部 handle clone，所有相關 task／WS 仍退出；逾時、IO 卡住及 Channel 滿載有可觀察結果 | Concurrency，JoinHandle／退出計數斷言 |
| MS-09 | 刪站與新增、start／stop、批次與單樁操作交錯時無孤兒設備或重複 Runtime；Ctrl+C 回收全部站 | Concurrency，假時鐘／Channel 假端 |
| MS-10 | 跨站並行建樁不超過全服務 50 支；預留失敗不留下半套新增；停止樁仍占額度，ramp-up 遵守服務上限 | Unit + Concurrency |
| MS-11 | Site 分組不改變個別樁功率；總功率為真實快照之和，缺資料時標示未知，不建立站級限流 | Unit，注入已知功率快照；真實端到端量測待 Meter Engine |
| MS-12 | UI 切站、建樁、編輯、複製、刪除、批次操作與 log 篩選正確；polling 不清空輸入／焦點；保留既有控制 | UI 手動驗收 + API Integration |
| MS-13 | 跨站 log 來源正確、同 ID 回覆不交叉配對、刪除設備後可按站查歷史、維持容量與敏感資料遮罩 | Unit + Integration |
| MS-14 | 既有 Boot／Heartbeat／Status、斷線恢復、Connector 控制與單樁電量雛形測試持續通過 | 全套既有測試回歸 |
| MS-15 | 動態變更重啟後回到 TOML；未新增資料庫或自動改寫舊設定；舊 seed 可重現 | Unit + Integration |

CSMS「可獨立控制每支樁」的本次驗收先涵蓋既有已支援流程和正確路由；RemoteStart／RemoteStop、交易、MeterValues／ChargingProfile 的端到端驗收仍依各 action 的實作進度，不把未支援功能算作已通過。

## 10. 最小必要程式碼修改與順序

| 順序 | 檔案／元件 | 必要修改 |
| --- | --- | --- |
| 0 | 文件 | 已確認本 PRD、ADR-0003 及 §8 管理規則，維持現行 ADR 與規格一致，過時文件由 Git 歷史追溯 |
| 1 | `src/config.rs`、設定範例 | 雙格式讀取與正規化、Site metadata、空站、唯一 ID、全服務上限；保留 station.example.toml，另增多站範例 |
| 2 | `src/supervisor.rs` | 增服務管理佇列及 Site CRUD；舊 Station 以 facade 委派同一套流程；沿用建樁規則、明確 site_id、額度／ramp-up 與關閉競態管理 |
| 3 | `src/charger/actor.rs`、必要的 `src/transport/mod.rs` | 明確關閉／取消契約及回收路徑，保留 Session 狀態擁有權與 IO Channel 邊界 |
| 4 | `src/main.rs` | 啟動一個 Simulator、注入服務 API state、統一 Ctrl+C 回收所有站 |
| 5 | `src/api.rs`、`src/ocpp_log.rs` | Site CRUD／統計／批次、site_id 回應和篩選、設備編輯／Runtime 操作、歷史 log 來源 |
| 6 | `web/index.html`、`web/console.js` | 在既有控制台加入站層級，保留樁詳情與命令，標明未知量測 |
| 7 | `tests/charger_online.rs`、新增管理層／API 測試 | 重用本機假 CSMS，補 MS 案例與既有回歸；必要時抽共用 fixture，不重做測試框架 |
| 8 | `.AGENT.md`、PRD、ARCHITECTURE、SIMULATOR_CONSOLE、TESTING、README | 核准與實作時同步修正單場站描述和真實功能進度 |

不重寫 OCPP codec、Session 註冊／CALL 排程、單樁狀態機、功率與電量演算法；不新增站級電力控制器、資料庫或框架。

實作後依專案規範執行 `cargo fmt --all -- --check`、`cargo clippy --workspace --all-targets -- -D warnings`、`cargo test --workspace`。本次包含 Rust 管理層、前端、相容設定、API 與測試實作；不包含交易與量測引擎。


## 11. 實作與驗收追蹤

- `Simulator` 透過有界管理佇列保證服務額度、刪站和啟停序列化；查詢用短鎖快照。舊 `Station` Rust 入口以 facade 保留，沒有第二套設備邏輯。
- 既有單站 TOML、CLI、樁 ID 與平面 API 保留。Rust `Config` 的內部欄位改為 `sites: Vec<Station>`；直接取用舊 `config.station` 的 Rust 使用者需改用 `config.sites[0]`。
- Site／Charger CRUD、站級批次、設備編輯、Runtime 冷啟停、URL override、全服務額度與 log 來源已接到管理 UI。
- API 停止中回報 `stopping`；正常停止為 `stopped`；狀態工作意外退出為 `failed`。批次啟動遵守服務 ramp-up，停止／連線操作並行上限 8。
- 全服務 shutdown 先拒絕新工作，再回收設備；回收異常可觀察。管理工作已接收後即使 HTTP 取消也繼續完成。

| 案例 | 實作證據與限制 |
| --- | --- |
| MS-01、02、05、07、15 | `src/config_tests.rs`、`tests/multi_site.rs`、`tests/management_api.rs`：格式、metadata、CRUD、冷重啟、編輯限制、API 相容與動態資料不持久化 |
| MS-03、04、06、13 | `tests/multi_site.rs`、`src/ocpp_log.rs`、既有 session 測試：獨立 WS、同／跨站故障與斷線、部分失敗、來源篩選、同 message ID 配對。跨站 Rejected／panic／Heartbeat 時序另補專項案例；交易相關隔離待交易功能 |
| MS-08、09、10 | `src/supervisor/runtime.rs`、`src/charger/actor.rs`、`tests/multi_site.rs`：外部 Handle、Channel 滿載、逾時 abort／await、取消呼叫端、並行額度與刪站競態。服務 ramp-up 的精確時間邊界另有管理層測試 |
| MS-11 | API 驗證功率未知為 null；未新增站級電力控制。完整量測加總需等 Meter Engine，未宣稱端到端完成 |
| MS-12 | `tests/console_smoke.cjs`：真實 HTTP／瀏覽器操作，包含表單開啟後原目標站被刪除，不能改建到其他站。執行方式與環境限制見 TESTING |
| MS-14 | 既有 M1、協定與單樁邏輯測試保留並回歸 |

交易、ChargingProfile、完整 MeterValues 與雙槍均流尚未實作，不納入本次完成宣告；未來須維持本規格的每樁獨立性與 CSMS 邊界。

控制台視覺與右側設定 Drawer 規格見 [Simulator Console](SIMULATOR_CONSOLE.md)，仍沿用本文件的管理 API、停止後編輯與目標站固定規則。
