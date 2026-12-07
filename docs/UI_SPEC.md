# chargesim Simulator Console UI 規格

版本：0.2｜協定：OCPP 1.6J｜介面：繁體中文，協定名詞保留英文

依 Simulator Console 提案 0.1 調整成符合本專案的內容。實作在 `web/`；業務規則以 [PRD](PRD.md) 為準。

## 1. 目的與範圍

工程測試控制台，主要流程是：選樁 → 選槍 → 送出模擬命令 → 觀察狀態與 OCPP 訊息。

- chargesim：模擬樁、車輛條件、故障與斷線。不含 3D 場景、計費與 OCPI。
- 3D 場站視覺化移到未來的 CSMS，從 CSMS 的狀態 API 取資料，本專案不實作。舊版 3D 程式保留在 git 歷史（commit `d5f188d`）。
- Rust 引擎是模擬狀態的唯一來源。網頁只顯示 API 回傳的結果，不自行計算功率、電量或狀態。
- CSMS 只知道 OCPP 傳過去的資料，不能假設它看得到插槍動作、SoC 或溫度。

```mermaid
flowchart LR
 UI[Simulator Console] -->|模擬命令| E[chargesim]
 E -->|狀態與訊息紀錄| UI
 E <-->|OCPP 1.6J WebSocket| C[CSMS]
 C -->|CSMS 狀態 API| V[未來的 CSMS 3D 場站]
```

## 2. 頁面

| 頁面 | 內容 | 狀態 |
| --- | --- | --- |
| 充電樁 | 上方統計、左側搜尋與列表、右側設備詳情 | 已實作 |
| OCPP Logs | 真實收發的訊息，可依樁號、Action、Message ID 篩選 | 已實作 |
| 情境測試 | 全部斷線、全部恢復；批次建立用「新增充電樁」的數量欄位 | 部分實作；測試腳本未實作 |
| 交易監控 | 進行中交易、交易 ID、電量、功率 | M2 |

與提案的差異：

- 沒有「場站」頁：一個 process 就是一個場站（ADR-0002）。
- 「總覽」與充電樁頁合併，統計固定顯示在上方。
- 上限 50 支樁（PRD §3.6），列表不分頁。提案的「100 台以上」需先修改 PRD 的上限。

## 3. 設備詳情

| 分頁 | 內容 |
| --- | --- |
| 即時控制 | 每支槍的 OCPP 狀態、插槍、拔槍。M2 加入授權、啟停、功率、電量與 SoC |
| 設備資訊 | 連線網址、規格、廠牌型號、Heartbeat 間隔（唯讀） |
| 故障注入 | 整支樁的緊急停止與重置；單槍故障與清除 |
| OCPP 訊息 | 這支樁最近的訊息 |

- WebSocket 連線與 BootNotification 註冊狀態分開顯示。
- 「模擬斷線」會持續到按下「恢復連線」。斷線期間仍可插槍、拔槍，恢復後補送有變化的狀態。
- 按鈕依引擎狀態啟用；不合法的操作由後端拒絕，畫面顯示原因。
- 新增的樁自動使用最小的空號，CSMS 網址沿用設定檔。複製只帶入規格。刪除需確認，且不影響 CSMS 的資料。
- 新增與刪除只在執行期間有效，重新啟動後回到設定檔的內容。

## 4. 顯示規則

- 深色主題。狀態顏色一定搭配文字。
- 950px 以下改為上下排列，360px 不可水平溢出。
- 定期更新不可清除輸入內容、焦點或已展開的訊息。
- 模擬器沒有回應時，保留最後狀態並標示「狀態未知」。
- 尚未實作的功能不顯示假資料。

## 5. API

| Method | Path | 用途 |
| --- | --- | --- |
| GET | `/chargers`、`/chargers/{id}` | 狀態 |
| POST | `/chargers` | 新增；body 與設定檔的 `[[station.chargers]]` 相同，回傳樁號 |
| DELETE | `/chargers/{id}` | 從模擬器移除 |
| POST | `/chargers/{id}/{command}` | `fault`、`clear-fault`、`disconnect`、`connect` |
| POST | `/chargers/{id}/connectors/{n}/{command}` | `plug`、`unplug`、`fault`、`clear-fault` |
| GET | `/logs?charger={id}` | 最近 200 筆訊息，新的在前 |

沿用既有路徑，不採用提案的 `/api/simulator` 前綴。命令成功代表引擎已執行，因此不需要 command ID；M2 的啟停命令再評估重複送出的問題。網頁每 500ms 查詢一次，不使用事件通道。

## 6. OCPP 訊息紀錄

- 顯示 TX／RX、CALL／CALLRESULT／CALLERROR、Action、Message ID、回覆耗時與 payload。回覆的 Action 由相同 Message ID 的 CALL 找出。
- 遮罩 `idTag`、`parentIdTag` 與 `AuthorizationKey`。無法解析的訊框只記錄錯誤與長度。
- 全場站保留最近 1000 筆，只存在記憶體。
- TX 代表已交給連線送出，不代表 CSMS 已收到。

## 7. 尚未實作

- M2：授權、啟動與停止充電、交易監控、功率與電量。
- 待規劃：修改設備設定、EV 需求與 SoC、溫度、外部功率上限、雙槍功率分配、模組故障、延遲或遺失回覆、測試腳本。
- 待確認：提案引用的功率分配決策 MMF-001 不在本 repo；DC 槍數是否限制為雙槍（目前允許 1 到 10）。

## 8. 驗收

- 新增 AC 與 DC 樁、搜尋、切換、複製、刪除正常；超過 50 支時顯示錯誤。
- 插槍與拔槍依狀態機執行；不合法的操作顯示原因。
- 斷線與故障可區分；恢復連線後顯示真實狀態。
- 訊息紀錄是真實的 OCPP 訊息，不含卡號與金鑰。
- 頁面沒有 3D，也不載入外部資源。
