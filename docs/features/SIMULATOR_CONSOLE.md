# Simulator Console 儀表板

狀態：Accepted。依維護者於 2026-12-09 提供的畫面參考實作。管理模型與 API 沿用 [多場站管理](MULTI_SITE_MANAGEMENT.md)，架構邊界見 [ADR-0003](../adr/0003-multi-site-simulator-service.md)。

## 1. 版面與資料來源

- 深色底、深藍卡片、細框線、藍／綠狀態色，使用原生 HTML、CSS、JavaScript 與內嵌 SVG，不載入外部資源或新增框架。
- 頂部顯示 chargesim、OCPP 版本與服務可達狀態。Engine running 代表管理 API 可達；每樁的 WebSocket 與註冊狀態另外顯示。
- 四張統計卡顯示全服務的 Site 數、設備數／連線數、充電中槍口數與總輸出功率，與左側所選站的範圍分開。
- 左側為可展開／收合的 Site → Charger 樹，保留場站篩選、搜尋及新增設備入口。樹內可顯示 CP001 等簡稱，設備詳情與操作仍使用全域唯一 ID。
- 中央顯示選取設備的完整 ID、場站、規格、WebSocket／註冊／Runtime 狀態，以及每個 Connector 的半圓儀表與插拔槍操作。
- 功率圖區保留過去 60 秒的資訊位置；底部 OCPP Live Console 顯示該樁最近六筆真實收發紀錄，可展開 payload。完整紀錄頁維持原有篩選與最多 200 筆結果。
- 保留場站管理、故障注入、設備資訊、交易功能進度及站級情境操作。

目前引擎沒有整合功率、SoC、已充電量與歷史曲線，因此顯示「—／尚未提供」與空圖提示；不使用參考圖中的示意數字，不用額定功率代替量測，也不捏造充電交易或 OCPP 訊息。額定功率明確標示為整樁規格，不宣稱每槍各自擁有相同功率上限。

## 2. 設備設定 Drawer

- 設備設定與新增設備使用右側滑出的原生 dialog；不切換到另一個頁面。關閉按鈕、取消與 Escape 都可關閉，保留原頁選取位置。
- 分成「硬體規格」、「車輛模擬」、「OCPP」三個分頁，支援鍵盤操作與 tab 語意。
- 硬體規格：使用現有 kind、max_power_kw、connectors、connector_type、vendor、model；新增時另提供 count。
- Connector 電壓／電流目前沒有模型與管理契約，因此只顯示尚未提供，不加入看似可儲存的假欄位。
- 車輛模擬：清楚標示尚未提供，不產生 SoC、電池容量或充電需求的產品預設值。
- OCPP：沿用既有 csms_url 與 heartbeat_interval 更新能力；新增設備先繼承服務連線設定，建立後可停止設備再修改。
- 運行中的設備可開啟 Drawer 查閱，欄位與儲存停用，提供「停止設備以編輯」。停止完成後解鎖欄位，重新啟動規則沿用多場站規格。
- 500ms 定期更新只更新鎖定與可達狀態，不覆蓋未儲存的輸入、分頁或焦點。儲存途中停用按鈕，錯誤保留輸入供修改。
- Drawer 固定記住開啟時的設備 ID 或建樁目標站；該目標被移除時回錯誤，不切換到其他站／設備儲存。
- 修改會真正送到既有管理 API，僅在本次服務執行期間有效，不寫回 TOML。

## 3. 更新與可用性

- 定期查詢現有 `/sites`、`/chargers`、`/logs`；不改 OCPP、每樁狀態擁有權或 Runtime 規則。
- 查詢失敗時保留最後畫面，標示服務失聯、設備狀態未知與 console 暫停；停用需要最新狀態的設備操作與設定儲存。
- 狀態顏色搭配文字；控制項保留鍵盤焦點，樹的展開按鈕具有 aria-expanded，Drawer 分頁具有 aria-selected／aria-controls。
- 桌面並排場站樹與槍口卡片；窄螢幕改為上下排列。360px 不水平溢出，Drawer 使用螢幕全寬。
- 動畫尊重 prefers-reduced-motion。

## 4. 驗收

| ID | 驗收條件 | 證據 |
| --- | --- | --- |
| UI-01 | 四張全服務統計卡、Site／Charger 樹、切站與既有管理操作正常 | `tests/console_smoke.cjs`，沿用 MS-12 |
| UI-02 | 槍口卡片對應真實 Connector 數量與狀態；量測缺席顯示 — 和空曲線提示 | 同上 |
| UI-03 | 右側 Drawer 三分頁、關閉／Escape 正常；未提供能力不顯示假參數 | 同上 |
| UI-04 | 運行時設定唯讀，停止後可修改與儲存；polling 保留輸入，新增目標站刪除不會誤建至他站 | 同上 |
| UI-05 | 底部 console 使用真實 log，選取設備與完整 log 頁的篩選正確，遮罩沿用後端 | 瀏覽器驗收與既有 `ocpp_log` 測試 |
| UI-06 | 桌面、360px 與 Drawer 無水平溢出，畫面沒有 JavaScript 錯誤 | 瀏覽器驗收與預覽截圖 |

執行與環境需求見 [TESTING](../TESTING.md)。新增畫面不擴大交易、MeterValues、ChargingProfile 或車輛模擬的實作範圍。
