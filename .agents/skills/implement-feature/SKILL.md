---
name: implement-feature
description: Implement or change a feature in the Rust OCPP 1.6J Charger Simulator from an approved feature spec, preserving per-charger state ownership and verifying acceptance cases.
---

# Implement a charger feature

1. 找到現有入口、相關測試及功能規格。讀取 [架構](../../../docs/ARCHITECTURE.md) 與 [OCPP 規則](../../../docs/OCPP_RULES.md)。若工作是 BootNotification，讀取 [功能規格](../../../docs/features/BOOT_NOTIFICATION.md)。
2. 對照需求、OCA 協定與可追溯的既有決策，列出本次狀態轉移、事件、對外訊息與驗收案例。若重試、充電、授權等行為缺少依據，具體指出需要維護者決定的分支，先處理其餘有依據的部分。
3. 從正常入口接到既有每樁 Task。用 Channel 傳遞輸入事件與輸出指令，讓 WebSocket IO 專責連線和讀寫。由狀態擁有者核對連線與訊息 ID，處理逾時、取消及重複事件。
4. 以最小變更重用現有型別及測試設施。以每檔 300 行、每函式 40 行作審查目標。對重要公開 API、通道契約與狀態或時序不變量加上必要的 Rust doc comments。
5. 依功能規格驗收，計時測試用假時鐘，網路整合用本機對端。從 Cargo workspace 根目錄執行 `cargo fmt --all -- --check`、`cargo clippy --workspace --all-targets -- -D warnings`、`cargo test --workspace`，或使用專案已核准的等效命令。回報結果、未驗證項目及待決規則。
