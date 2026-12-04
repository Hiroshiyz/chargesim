---
name: debug-issue
description: Diagnose and fix reproducible bugs, panics, failing tests, and incorrect runtime behavior in the Rust OCPP 1.6J Charger Simulator. Use for issue investigation and repair, rather than new feature implementation or general code review.
---

# Debug a charger issue

1. 先讀取專案根目錄的 `.AGENT.md`，檢查工作區 diff，保留使用者未提交的修改。根據症狀定位正常入口、相關模組及測試，讀取 [架構](../../../docs/ARCHITECTURE.md)、[OCPP 規則](../../../docs/OCPP_RULES.md) 與相關功能規格；涉及 BootNotification 時讀取 [功能規格](../../../docs/features/BOOT_NOTIFICATION.md)。以現有程式確認哪些 Task、Channel 或連線機制已實作，不將規劃中的架構當成現況。
2. 用實際輸入、錯誤訊息、日誌或失敗測試建立最小重現，記錄預期與實際結果。缺少資訊時先查現有程式和測試，再詢問會影響定位的資訊；尚未重現時明確標示假設，不把推測當成根因。
3. 沿輸入、解碼、事件處理、狀態轉移到輸出的資料流驗證假設。panic 使用 backtrace；協定問題核對訊框、payload、message ID 與錯誤分類；非同步問題追蹤狀態擁有者、Channel 回壓、取消、逾時及連線世代。只檢查與症狀有關的路徑。
4. 以可觀察的證據區分根因與連帶症狀。預期行為須能追溯至已核准規格或協定來源；規則缺漏或來源衝突時列出具體待決分支，先完成可獨立進行的診斷，不自行決定重試、授權、交易或充電政策。
5. 使用者要求修復時，以最小變更修正根因並補上能在修復前失敗、修復後通過的回歸測試；只要求診斷時回報證據與建議修法。依問題補足相關邊界或錯誤路徑，計時使用可控時鐘，網路測試優先使用本機對端。維持每樁狀態擁有權及模組邊界，避免以吞錯、放寬驗證、刪測試或無依據的延遲掩蓋問題。
6. 先執行重現或針對性測試確認修復，再依專案要求執行 `cargo fmt --all -- --check`、`cargo clippy --workspace --all-targets -- -D warnings`、`cargo test --workspace`。區分本次引入的失敗與既有問題；未執行或無法通過的檢查須說明原因，不順便修改無關程式。
7. 用繁體中文回報症狀、重現方式、根因證據、修改檔案、驗證結果與剩餘限制。若無法確認根因，說明已排除的假設及下一個能區分原因的檢查；必要時補充本次相關的 Rust 概念與待決業務規則。
