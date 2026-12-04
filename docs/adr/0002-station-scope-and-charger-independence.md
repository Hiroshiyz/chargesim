# 0002. 一個 process 一個場站，樁彼此獨立

- 狀態：Accepted
- 日期：2026-12-04

## 背景

原 PRD 的設定支援多個 CPO 與多個場站，並要求「同一 idTag 不得同時在兩槍充電」。這個限制跨越樁的邊界，若在模擬器內實作，需要一個跨樁共享、可變的卡號分配者，破壞每樁獨立的模型。真實充電樁之間也不互相協調；這類限制本來由 Central System 透過 idTagInfo（例如 `ConcurrentTx`）回覆。

## 決策

- 一個模擬器 process 只模擬一個場站；需要多個場站時啟動多個 process，各自使用自己的設定檔與 state_file。
- 每支樁彼此獨立，不共享可變狀態，也不在模擬器內協調跨樁業務規則。
- 卡號池在啟動時載入為唯讀資料，各樁依 seed 自行選用。
- 跨樁限制交由 CSMS 判斷。模擬器把任何非 Accepted 的 idTagInfo（含 `ConcurrentTx`）視為授權失敗，走 PRD §3.4 的拒絕流程。

## 後果

- 模擬器內不需要 TokenPool actor 或其他跨樁鎖。
- 唯讀的共享資料（設定、卡號池）可用 `Arc` 共享；可變狀態仍只屬於各樁狀態 Task。
- 不同樁可能同時選到同一 idTag，這是預期行為，可用來驗證 CSMS 的 `ConcurrentTx` 處理。
- 程序層級的資源（state_file、REST API port、TUI、Ctrl+C 處理）仍由 process 內的 supervisor 統一管理；state_file 的寫入方式待決（PRD §7）。
- 多個 process 同機執行時，port 與檔案路徑必須可設定，避免互相覆蓋。

## 考慮過的替代方案

- **集中 TokenPool actor 借還 idTag**：能在模擬器內保證限制，但引入跨樁共享狀態，且讓模擬器替 CSMS 做判斷。未採用。
- **啟動時依 seed 靜態分配卡號給各樁**：避免衝突，但會讓模擬器無法產生 CSMS 應該拒絕的情境。未採用。
