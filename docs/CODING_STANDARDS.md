# Rust Coding Standards

適用於本 repository 的所有 Rust 程式。架構邊界見 [ARCHITECTURE](ARCHITECTURE.md)，測試要求見 [TESTING](TESTING.md)。

## 量化目標

| 項目 | 目標 | 工具 |
| --- | --- | --- |
| Rust 檔案長度 | 不超過 300 行（含測試模組時可放寬，但需說明） | 審查 |
| Function 長度 | 不超過 40 行 | `clippy.toml`：`too-many-lines-threshold = 40` |
| Function 參數 | 不超過 5 個；超過時考慮參數 struct | `clippy.toml`：`too-many-arguments-threshold = 5` |
| 巢狀邏輯 | 不超過 3 層；優先用 early return、`?`、`let-else` | 審查 |
| 行寬 | 100 字元 | `rustfmt.toml`：`max_width = 100` |

這些是審查目標，不是硬性切割標準：

- 不為了減少行數，把簡單函式過度拆分。
- 不為了減少程式碼而犧牲可讀性。
- 超出建議限制時，必須在 PR 或程式註解說明原因（例如完整列舉狀態轉移的 `match`）。

## 模組

- 每個模組有清楚的單一職責，名稱反映其職責。
- 依 [ARCHITECTURE](ARCHITECTURE.md) 的分層放置；Domain 不依賴 Tokio、WebSocket 或檔案 IO。
- 先寫具體型別讓功能能跑起來，確認需要多種實作時再抽 trait 或泛型。

## 命名

- 函式、變數、模組用 `snake_case`；struct、enum、trait 用 `PascalCase`；常數用 `SCREAMING_SNAKE_CASE`。
- 名稱描述意圖與單位，例如 `meter_wh`、`max_power_kw`、`timeout_secs`。
- OCPP JSON 欄位用 `#[serde(rename_all = "camelCase")]` 對應，Rust 端維持 `snake_case`。

## 文件註解

- 所有 `pub` function、struct、enum、trait 必須有 `///` 文件註解。
- 複雜 function 描述目的、輸入（含單位）、輸出、錯誤與重要邏輯。
- 依行為補 `# Errors`（回傳 `Result` 時）、`# Panics`（可能 panic 時）、`# Safety`（不使用 `unsafe`，僅保留規則）。
- 模組層級用 `//!` 說明職責；狀態擁有權、Channel 契約、時序條件必須寫明。
- 業務說明與註解用繁體中文，Rust、OCPP 與技術名詞保留英文。
- 註解說明「為什麼」，不逐行翻譯程式在做什麼；不在每一行加上沒有意義的註解。
- 修改程式時同步更新相關註解。

## Ownership 與並行

- 每支樁的可變狀態只有一個擁有者（狀態 Task），外部透過 Channel 溝通（[ADR-0001](adr/0001-charger-state-task-and-io-task.md)）。
- 不用 `Arc<Mutex<T>>` 共享樁狀態。唯讀資料可用 `Arc<T>` 共享。
- 若確實需要鎖，不得在持有鎖時 `.await` 或執行 IO。
- 不在 async worker thread 上呼叫阻塞操作（同步檔案 IO、`std::thread::sleep`）；必要時用 `tokio::task::spawn_blocking` 並說明。
- 為了通過 borrow checker 而 `.clone()` 時，在註解或 PR 說明原因；優先考慮借用或轉移所有權。
- Channel 預設有界；處理 `send` 失敗（接收端已關閉）與 `recv` 回傳 `None`，不靜默忽略。
- 每個長時間執行的 Task 必須有明確的關閉與取消路徑。

## 錯誤處理

- 可恢復的失敗用 `Result<T, E>`。
- 函式庫層以 `thiserror` 定義明確的錯誤 enum，分 Domain、Protocol、Application、Infrastructure；`main` 與頂層組裝用 `anyhow`。
- 不把所有錯誤轉成 `String`；保留來源錯誤（`#[source]`／`#[from]`）。
- 不在外部輸入（網路、檔案、JSON、設定）路徑使用 `unwrap()`／`expect()`。測試與確定不會失敗的地方可用，並註明原因。
- 不得靜默忽略錯誤（`let _ = ...` 需說明為何可忽略）。
- 協定錯誤與業務拒絕分開表示（見 [OCPP 規則](OCPP_RULES.md#callerror-錯誤碼)）。

## Async 與時間

- 業務程式不直接呼叫 `Utc::now()`、`Instant::now()`；一律透過 `clock.rs` 的抽象，讓測試可控制時間。
- 計算期限用單調時鐘；OCPP timestamp 用 UTC 牆上時間。
- 不用真實 `sleep` 等待條件；測試使用 `tokio::time::pause()`／`advance()`。

## 業務規則保護

以下內容不得擅自新增或修改，缺少規則時列出假設並請維護者決定：

- 充電樁與 connector 狀態轉移
- OCPP 協定行為
- 授權要求與交易生命週期
- 電量計算、功率限制等業務演算法
- 離線充電、重試與對帳策略

核准的業務變更必須同時更新測試與功能規格（見 [TESTING](TESTING.md#業務變更與測試同步)）。

## 依賴與安全

- 不使用 `unsafe`，除非取得明確同意。
- 新增 [PRD §3.8](PRD.md#38-程式結構與套件) 以外的 crate 前，先說明理由並取得同意。
- 紀錄（log）不得包含密碼、AuthorizationKey 或私鑰。

## Log

- 使用 `tracing`，每筆帶 `charge_point_id`；連線相關帶連線世代，交易相關帶 `transaction_id`。
- 不在函式庫程式使用 `println!` 輸出執行資訊；CLI 輸出與 log 分開。

## 檢查命令

與 CI（`.github/workflows/charger-simulator-ci.yml`）一致：

```bash
cargo fmt --all -- --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
```
