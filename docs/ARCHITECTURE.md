# Rust OCPP 1.6J Charger Simulator 架構

本文件定義新增與修改功能時必須維持的責任邊界。產品需求見 [PRD](PRD.md)，協定規則見 [OCPP 規則](OCPP_RULES.md)，決策理由見 [ADR](adr/README.md)。

本文件描述**目標架構**，現況以程式為準。M1 已完成每樁狀態 Task、IO Task、supervisor、設定與控制 API；交易、持久化、`--speed` 與 TUI 尚未實作。

多場站管理已核准並實作，見 [ADR-0003](adr/0003-multi-site-simulator-service.md) 與 [多場站 PRD](features/MULTI_SITE_MANAGEMENT.md)。每樁以一個 spawn 內 join 狀態與 IO future，管理層持有 JoinHandle，不建立另一個監看 task。

## 範圍

- 一個 process／Tokio runtime 管理多個 Site，每站有自己的設備清單；共用一組 API。全服務含停止設備最多 50 支，ramp-up 統一計算（ADR-0003）。
- Site 只提供管理與統計，不做契約容量、負載平衡、站級限流、電力調度或計費。
- 樁之間不共享可變狀態，也不做跨樁業務協調。唯讀資料（設定、卡號池）可以 `Arc` 共享。

## 分層與模組對照

| 層 | 責任 | 目標模組 | 現況 |
| --- | --- | --- | --- |
| Domain | connector 狀態機、交易、電量與功率計算、車輛模型。純邏輯，不依賴 Tokio 或網路 | `charger/`（狀態機部分）、`vehicle.rs`、`signing.rs` | `charger/connector.rs`（M1 狀態）；`charger.rs` 的電量累加仍是雛形 |
| OCPP | 訊框與 payload 編解碼、格式驗證、action 模型。同步、無狀態 | `ocpp/` | `src/ocpp/`：codec 與 4 個 action 模型 |
| Application | 每樁狀態 Task、supervisor、事件與命令路由、計時 | `charger/session.rs`（註冊與 CALL 排程，不做 IO）、`charger/actor.rs`（Task）、`supervisor.rs`、`supervisor/`、`clock.rs` |
| Infrastructure | WebSocket IO Task、state_file、設定載入、TUI、REST API、metrics、log | `transport/`、`state.rs`、`config.rs`、`tui/`、`api.rs`、`web/`、`metrics.rs` | `transport/`、`config.rs`、`api.rs`、`web/` 已實作 |

依賴方向：Infrastructure → Application → Domain／OCPP。Domain 不得 import Tokio、WebSocket 或 OCPP wire 型別以外的基礎設施；OCPP codec 不得改變業務狀態。跨層搬移檔案需在 PR 說明理由。

## 執行元件

```text
Simulator 管理佇列：管理多 Site，持有各樁 JoinHandle，處理 Ctrl+C

CLI / TUI / REST ──ChargerCommand──────────► 每樁狀態 Task ◄── 計時事件
                 ◄──快照（request/reply）───      │   ▲
                                         傳送指令 │   │ 入站事件、連線世代、斷線
                                                  ▼   │
Central System ◄────────WebSocket────────► 每樁 IO Task

每樁狀態 Task ──保存快照──► state_file（寫入方式待決）
```

### Supervisor

- `Simulator` 是服務入口，`supervisor/manager.rs` 唯一擁有管理資料；經有界 mpsc 序列化建立、刪除、編輯、Runtime 啟停，已接收工作不因 HTTP 取消而中止。
- Site／Charger metadata 快照使用短 RwLock；設備狀態仍透過各樁 Channel／watch 快照讀取，沒有鎖跨 await。舊 `Station` Rust 入口以 facade 委派同一套流程。
- stop 明確通知狀態處理結束，等待 IO 退出；15 秒後 abort 並 await，外部 handle clone 不妨礙回收。ID 和額度只在回收後釋放；stop 保留設定，start 是冷啟動 Session 並重新 Boot。
- 站級批次操作回逐樁結果，停止／連線最多並行 8 支；管理操作序列化期間其他樁的 Heartbeat／OCPP 照常運作。

- 讀取並驗證所有站的設定，卡號池與 state_file 完成後再載入，依 `ramp_up_per_second` 逐步建立各樁的狀態 Task 與 IO Task。
- 持有所有樁的命令 Channel 傳送端，讓 CLI／TUI／REST 依 Charge Point ID 路由。
- 辨識 Task 結束：狀態處理 Channel 關閉後 API 回報 failed，JoinHandle 在 stop／移除／重啟時回收並回報異常，不影響其他樁。不自動重建失敗設備。
- 處理 Ctrl+C：先拒絕新的管理工作並回收所有設備，再結束 API。未來加入交易後，須在回收前補齊停止／保存流程，交易關閉期限仍見 PRD §7。

### 每樁狀態 Task（[ADR-0003](adr/0003-multi-site-simulator-service.md)）

- 唯一擁有該樁的註冊狀態、connector、交易、pending CALL、業務計時。依序消費事件並執行狀態轉移。
- 外部只能透過 Channel 送事件或命令；讀取狀態用快照或 request/reply（`oneshot`），不得取得可修改的引用。
- 持有會影響狀態轉移的 OCPP 待回覆資訊（action、message ID、連線世代、期限），把協定結果轉成業務動作。
- 狀態機邏輯放在 Domain 層的純函式或型別上，Task 只負責呼叫與排程，讓狀態轉移可不經 Tokio 測試。

### 每樁 IO Task

- 擁有 WebSocket：握手、讀寫、ping／pong 與 close 控制訊框、退避重連。
- 每次建立連線分配新的連線世代並回報給狀態 Task；回報入站文字訊框、斷線與寫入失敗。
- 只在傳送指令指定的有效世代上寫入；不解讀 OCPP 業務意義。

### 時鐘

| 用途 | 時鐘 | 規則 |
| --- | --- | --- |
| 逾時、重試、Heartbeat、MeterValues 間隔 | 單調時鐘（`tokio::time::Instant`） | 測試用 `tokio::time::pause()`／`advance()`；不得用牆上時間計算期限 |
| OCPP timestamp 欄位 | UTC 牆上時間 | 由 `clock.rs` 提供，可被 BootNotification `currentTime` 校正 |
| 車輛與充電模擬 | 模擬時間 | `--speed` 的倍率只套用在這裡；協定計時與 OCPP timestamp 不加速（PRD §3.7） |

所有取得時間的地方都經過 `clock.rs` 的抽象，不在業務程式內直接呼叫 `Utc::now()` 或 `Instant::now()`。

### 持久化

- state_file 保存電表讀數、未結束交易、樁私鑰（PRD §3.6）。
- 狀態 Task 決定**何時**需要保存並提供快照；檔案寫入屬 Infrastructure。寫入方式（單一寫入 Task 收集各樁快照，或每樁分檔）待決（PRD §7）；決定後新增 ADR。
- 寫入失敗必須可觀察，不得以空狀態覆蓋既有檔案。

## 事件、回壓與生命週期

- 使用 Tokio 具型別的 Channel。傳送指令含連線世代；入站事件可辨認來源世代。對同一樁比較連線世代與 message ID，防止舊回覆或舊計時事件提交到新連線。
- 預設使用有界 Channel，容量由設定或常數集中定義。狀態 Task ↔ IO Task 是雙向通道：任一方在對方滿載時不得無限等待，必須能同時處理斷線、取消與關閉，避免互等死鎖。
- 重要事件（交易、註冊結果）投遞失敗必須記錄並可觀察；不得以 `let _ = tx.send(..)` 靜默丟棄。
- 只有狀態 Task 決定何時重試及何時開放業務事件。計時到期以事件回報。相同事件重複抵達時，先確認狀態與待處理紀錄仍有效再執行。
- 斷線、寫入失敗或取消時，清理對應的 pending 紀錄，讓既有恢復流程取得明確結果，不留下永久等待。
- 正常關閉：停止接受工作 → 結束交易 → 保存 → 關閉連線 → 回收計時與 IO Task。

## 錯誤與觀測

- 函式庫層以 `thiserror` 定義錯誤 enum，分 Domain、Protocol（現有 `OcppError`）、Application、Infrastructure；`main` 與頂層組裝用 `anyhow`。
- 協定錯誤與業務拒絕分開：CALLERROR、格式錯誤屬 Protocol；`Rejected`、`Blocked` 等是合法回覆，屬業務結果。
- Log 使用 `tracing`，每筆帶 `charge_point_id`；與連線相關的帶連線世代，與交易相關的帶 `transaction_id`。紀錄不得包含密碼或私鑰。

## 審查目標

程式規範見 [CODING_STANDARDS](CODING_STANDARDS.md)；測試分層（含假時鐘、本機對端、多樁隔離）見 [TESTING](TESTING.md)。

相關文件：[PRD](PRD.md)、[OCPP 規則](OCPP_RULES.md)、[功能索引](features/README.md)、[ADR](adr/README.md)。
