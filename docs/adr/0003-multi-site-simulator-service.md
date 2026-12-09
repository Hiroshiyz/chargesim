# 0003. 單一 Simulator Service 管理多場站

- 狀態：Accepted
- 核准：維護者於 2026-12-09 確認依此方案實作
- 日期：2026-12-09

## 背景

單一服務管理多個虛擬場站，以減少部署數量並測試跨場站設備情境。每樁的設備狀態與 OCPP WebSocket 必須維持獨立；管理層只處理分組、設定、生命週期與觀測，不執行跨樁充電業務或電力調度。

產品需求與驗收追蹤見 [多場站管理 PRD](../features/MULTI_SITE_MANAGEMENT.md)。本文件統一記錄現行服務範圍、每樁執行模型與 CSMS 責任邊界。

## 決策

- 一個 process 使用一個 Tokio runtime、一組管理 API／網頁介面，管理多個 Site。每個 Site 是設備分組，不需要獨立 runtime、VM 或常駐 Site task。
- 在既有 `supervisor.rs` 增加服務入口 `Simulator`；單一 `Manager` 透過有界佇列擁有 Site 清單、服務設定、總額度與設備 Runtime。舊 `Station` Rust 入口保留為單站 facade，委派同一套流程，不維護第二套建樁邏輯。產品與管理模型使用 Site。
- Site 擁有 metadata 和 Charger 清單；設備可變狀態仍唯一屬於各樁 `Session`。可變的管理清單和觀測 log 可以有短鎖，但不得因此共享設備或交易狀態，不持鎖跨 `.await`。
- Charger ID 沿用 `{site_id}-CP{三位數}`，作為預設 OCPP Identity；`site_id` 唯一且不可就地改名。改站、任意修改 Identity 暫不包含在最小版本。
- 每樁狀態與 IO 維持 Channel 邊界。現有程式用一次 `tokio::spawn` 包含 `tokio::join!(actor.run(...), transport::run(...))`，管理層持有 JoinHandle，透過狀態處理 Channel 關閉辨識失敗。狀態與 IO 是兩個職責分離的 future，不是兩次獨立 spawn。
- 狀態處理是該樁可變設備狀態的唯一擁有者：依序處理註冊、connector、pending CALL 與業務計時；交易、MeterValues 和 ChargingProfile 實作後也維持相同擁有權。外部只能透過 Channel 送命令或讀取快照。
- IO 處理擁有 WebSocket，負責握手、讀寫、控制訊框和退避重連，不解讀 OCPP 業務。每次連線建立新的世代，狀態處理以世代和 message ID 隔離舊事件；重連不重建 Session。
- 雙向通道有界，必須處理滿載、關閉、取消及投遞失敗，避免互等死鎖。狀態邏輯可用 Channel 假端驗證，IO 使用本機 WebSocket 對端測試。
- 跨樁業務限制由 CSMS 判斷，例如同一 idTag 同時充電。非 Accepted 的 idTagInfo（含 ConcurrentTx）沿用授權失敗流程，不在 Simulator 內協調卡號占用。
- 卡號池實作後在啟動時載入為唯讀資料，各樁依 seed 自行選用；不同樁可選到同一 idTag，不設集中 TokenPool 借還或靜態獨占分配。
- Site 不執行契約容量、跨樁負載平衡、站級限流、功率分配、能源調度或計費；這些策略由 CSMS／外部能源管理系統負責。單樁既有功率與電量規則繼續適用。
- 批次操作由管理層分派個別 Charger 命令，回報逐樁結果，不建立跨樁業務狀態機或功率控制器。
- 關閉必須能明確取消、等待及回收 task，不依賴所有 `ChargerHandle` clone 消失。刪站期間拒絕新建與重啟該站設備；服務關閉期間拒絕新增場站與設備。
- 新設定支援 `[[sites]]`／`[[sites.chargers]]`；舊 `[station]`／`[[station.chargers]]` 正規化成單一 Site。混用兩種格式應報錯，不推測合併。
- 預設服務總上限維持 50 支樁，不隨 Site 數量放大；服務共用 ramp-up 額度。兩者已隨本提案核准。
- 不加入資料庫或持久化遷移。動態變更先沿用執行期間有效；state_file 仍屬後續功能。

## 後果

- 主要變更集中在 config、supervisor、API、管理 UI 和資源生命週期；協定、單樁狀態機與演算法沿用。
- 維持 Charger ID 全域唯一，CSMS 仍逐樁連線及控制；Simulator 的分組不會自動建立 CSMS 場站資料。
- 一個 process 故障仍會影響其全部 Site；每樁邏輯隔離不等於 process、CPU 或記憶體故障隔離。
- 舊設定與既有明確 Charger ID 的 API 保留；新增樁 API 在多場站時須明確指定目標 Site。
- 已確認目前 M1 stop 回收 Runtime、start 重新 Boot；設備設定只在停止後修改。未來交易能力加入時，仍須先實作交易停止／保存規格，不能以丟棄 Session 偷渡交易資料遺失。

## 考慮過的替代方案

- **每站一個 process**：增加部署數量，不符合單服務管理需求。
- **展平所有 Charger，僅加 site_id**：可行；本次維持 Site 內設備集合及既有 ID／建樁規則，並由單一管理擁有者統一生命週期與全服務額度。Station 入口透過 facade 重用管理流程。
- **每站新增 actor 或 runtime**：目前沒有站級業務狀態或電力調度需求，無需增加此執行層。

## 實作補充

管理命令使用單一有界佇列，避免跨站新增／刪除／重啟競態；已接收工作不隨 HTTP 取消。管理查詢用短鎖複製 metadata／Handle，不持鎖跨 await。這個服務管理工作不參與 OCPP 業務，也不為每站建立 actor。站級停止和連線操作最多同時推進 8 支樁；啟動按服務 ramp-up 依序執行。Runtime 關閉等待 15 秒，到期 abort 並 await JoinHandle，逐樁回報失敗。
