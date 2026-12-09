# 測試策略

本文件定義 Charger Simulator 的測試分層、放置位置與同步規則。程式規範見 [CODING_STANDARDS](CODING_STANDARDS.md)，驗收案例來自各 [功能規格](features/README.md)。

多場站案例為 [MS-01～MS-15](features/MULTI_SITE_MANAGEMENT.md)，實際覆蓋見該規格 §11。`tests/multi_site.rs` 驗證跨站隔離、批次、取消、額度與回收；`tests/management_api.rs` 經真實本機 HTTP 驗證管理契約；`tests/charger_online.rs` 保留既有單站回歸，共用假 CSMS 位於 `tests/common/`。Runtime 逾時和 Channel 滿載以假時鐘測試。

## 原則

- 測試必須是決定性的：固定 seed、可控時鐘、本機對端；不連外部 CSMS，不依賴真實時間或執行順序。
- 不使用真實 `sleep`。時間相關測試用 `tokio::time::pause()`／`advance()` 或 `clock.rs` 的假時鐘。
- 每個行為變更涵蓋：預期情境、不合法輸入、邊界條件。
- 狀態機與業務邏輯在不經網路的情況下測試。
- 不得為了讓 CI 通過而刪除或停用測試；暫時無法執行的測試需標 `#[ignore = "原因"]` 並在 PR 說明。
- 測試名稱描述行為，例如 `rejected_boot_blocks_outbound_calls_until_interval`。實作功能規格的驗收案例時，在測試的 `///` 註解標註案例編號（例如 `/// BN-04`）。

## 四層測試

| 層 | 驗證什麼 | 放置位置 | 需要 Tokio | 需要網路 |
| --- | --- | --- | --- | --- |
| Unit | 單一型別或函式的業務邏輯 | 同檔 `#[cfg(test)] mod tests` | 否 | 否 |
| Protocol | OCPP 訊框、payload、配對與錯誤映射 | 同檔 `mod tests` 或 `tests/ocpp_*.rs` | 否 | 否 |
| Integration | 從正常入口串起多個元件的完整流程 | `tests/` | 是 | 本機對端 |
| Concurrency | 多樁隔離、回壓、取消、關閉、競態時序 | `tests/` | 是（`pause()`） | 本機對端或 Channel 假端 |

### 1. Unit

驗證 Domain 層的純邏輯，不建立 Task、Channel 或連線。

- connector 狀態機：每個合法轉換成功、每個不合法轉換被拒絕（建議 table-driven 列出全部組合）。
- 電量與功率：`add_energy` 的單位換算、功率上限截斷、`seconds = 0`、溢位邊界。
- 設定驗證：必填欄位、範圍、ID 產生規則（`{station_id}-CP{三位數}` 對同一設定永遠相同）。
- 車輛模型、OCMF 簽章與驗章（M3.5）。
- 錯誤型別的 `Display` 與來源保留。

### 2. Protocol

驗證 OCPP 層，只用字串與型別，不建立連線。

- 三種訊框的 round trip；錯誤長度、型別、非物件 payload、超長 ID 被拒絕。
- 每個 action 模型：必填欄位、optional 缺席 vs `null`、未知欄位、枚舉值、字串長度上限、camelCase 對應。
- CALLRESULT 依 pending 的 action 解析；CALLERROR 不被當成成功回覆。
- `OcppError` → CALLERROR errorCode 的映射（映射決定後）。
- 未支援 action 回 `NotImplemented` 且沿用原 ID。
- 狀態 Task 的協定決策（給定 pending 與入站訊框 → 預期的傳送指令與狀態），以 Channel 假端驅動，不經 WebSocket。

現有證據：`src/ocpp/*.rs` 的 unit tests 與 `tests/ocpp_protocol.rs`。

### 3. Integration

從正常啟動入口（supervisor 或樁建立函式）開始，搭配 `tests/` 內的本機 WebSocket 對端（假 CSMS）。

- 握手：URL 識別、`ocpp1.6` 子協定、文字訊框；子協定協商失敗或認證失敗時不進入已註冊。
- M1 流程：Boot → Heartbeat → StatusNotification。
- M2 流程：三種啟動方式 → StartTransaction → MeterValues → StopTransaction，電量遞增且一致。
- 遠端指令：RemoteStart／RemoteStop、Reset、ChangeAvailability 等的回覆與狀態變化。
- 持久化：寫入 state_file 後重啟，電表接續、未結束交易補送 Reboot Stop。

假 CSMS 必須可程式化：指定每個 action 的回覆、延遲、CALLERROR、斷線，並記錄收到的訊框供斷言。假 CSMS 只存在測試程式中，不進入產品程式碼。

### 4. Concurrency

使用 `#[tokio::test(start_paused = true)]` 控制時間，驗證多個 Task 之間的互動。

- 多樁隔離：樁 A 斷線、被 Rejected 或 panic 時，樁 B 的 Heartbeat、交易、pending CALL 不受影響；兩樁使用相同 message ID 不互相配對。
- 單一 pending CALL：第一筆等待時第二筆排隊；回覆或 30 秒逾時後才推進，等待期間仍可回覆入站 CALL。
- 連線世代：斷線前 CALL 的回覆在新連線抵達時被忽略；舊計時事件不作用於新狀態。
- 回壓：有界 Channel 滿載時不死鎖，仍可處理斷線與關閉。
- 取消與關閉：Ctrl+C 時先結束交易再關閉；關閉後沒有殘留 Task（以 `JoinHandle` 或計數斷言）。
- 重連退避：固定 jitter seed 驗證 1、2、4… 秒上限 60 秒，不重疊撥號。
- 同時事件：拔槍與 RemoteStop 同時到達只產生一筆 StopTransaction。

## 業務變更與測試同步

新增或修改業務邏輯時，測試與文件必須在**同一個變更**中更新：

1. 先更新或確認對應的功能規格（`docs/features/`）與驗收案例編號；涉及 PRD 決策的先取得維護者核准。
2. 依下表新增或修改測試，並在測試註解標註案例編號。
3. 移除或改變既有行為時，修改原有測試的預期，不得直接刪除；確實不再適用的測試在 PR 說明原因。
4. 功能規格中仍無法測試的案例，在規格與 PR 中標示原因。

| 變更類型 | 至少需要的測試層 |
| --- | --- |
| 狀態轉移、電量／功率計算、設定規則 | Unit |
| 新 action 或欄位、錯誤映射、配對規則 | Protocol |
| 新的對外流程、遠端指令、持久化 | Protocol + Integration |
| 計時、重試、重連、Channel、Task 生命週期 | Concurrency |
| 跨多個以上類別 | 每個涉及的層都要 |

審查時以「這次變更的行為有沒有一個在變更前會失敗的測試」作為判斷依據。

## 測試資料與輔助

- seed、interval、逾時等數值在測試中明確注入；測試專用值不得成為產品預設值。
- 測試用 ID 與卡號使用 `SIM` 前綴，與 PRD 的資料區隔規則一致。
- 共用的 fixture 與假 CSMS 放在 `tests/common/`（建立時）。
- 測試可使用 `unwrap()`／`expect()`；優先讓測試回傳 `Result` 並用 `?`，失敗訊息更清楚。

## 執行

與 CI（`.github/workflows/charger-simulator-ci.yml`）一致：

```bash
cargo fmt --all -- --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
```

回報結果時只陳述實際執行過的命令與輸出。


## 控制台瀏覽器驗收

`tests/console_smoke.cjs` 使用實際服務與暫存空設定，驗證 Site CRUD、站別篩選、建樁／編輯／複製、Runtime 啟停、polling 輸入保留、批次／log 頁、儀表板、場站樹、三分頁設定 Drawer、停止後編輯、未知量測呈現和 360px 版面（UI-01～UI-06）。測試會自動關閉本機服務與瀏覽器，不修改專案設定。

需在環境另備 `playwright-core`、Chromium 及其共用函式庫；這不是產品依賴，不改 Cargo／前端依賴。可用 `PLAYWRIGHT_MODULE` 指定模組路徑、`CHROMIUM_PATH` 指定瀏覽器。需允許綁定本機 TCP 埠。

```sh
cargo build
node --check web/console.js
node tests/console_smoke.cjs
```

Meter Engine、交易與 ChargingProfile 尚未整合，MS-11 真實功率加總與交易中的停止／恢復不列為本次已完成的端到端驗收。

本次驗證已執行 Rust 格式／Clippy／全部測試，以及 Chromium 控制台驗收。執行環境的本機 socket 需額外開放；Chromium 使用環境既有的瀏覽器、playwright-core 與暫存共用函式庫，未新增產品依賴。

可選擇設定 `DASHBOARD_SCREENSHOT_DIR` 輸出桌面儀表板、設定 Drawer 與手機 Drawer 的預覽截圖。截圖使用真實 API 狀態，量測缺席時保留未知。
