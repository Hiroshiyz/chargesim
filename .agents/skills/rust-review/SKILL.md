---
name: rust-review
description: Review Rust changes for the OCPP 1.6J Charger Simulator, focusing on ownership, async lifecycle, protocol behavior, tests, and maintainability.
---

# Review Rust changes

先對照 diff、正常入口、[架構](../../../docs/ARCHITECTURE.md)、[OCPP 規則](../../../docs/OCPP_RULES.md) 與相關功能規格。BootNotification 變更以 [功能規格](../../../docs/features/BOOT_NOTIFICATION.md) 的案例驗收。

- **擁有權**　確認每樁只有一個寫入狀態的 Task。沿著 Channel 追蹤狀態修改、IO 完成與計時事件。檢查共享可變狀態、跨 `.await` 的鎖及無必要的 clone。
- **非同步生命週期**　檢查滿載 Channel、取消、斷線、寫入失敗及 Task 回收。確認舊連線或舊計時事件不能更新現行狀態，兩樁仍可各自進展。
- **協定與業務**　檢查 OCPP 訊框及回覆配對、狀態限制與邊界輸入。對新預設值、重試或交易規則追查來源，指出任何未核准的產品行為。
- **可讀性**　以每檔 300 行、每函式 40 行作為檢查責任是否集中的目標。檢查重要公開 API、Channel 契約及非直覺時序是否有必要的 Rust doc comments。
- **驗證**　比對測試與驗收案例。可執行時查核 fmt、clippy、test，並把未執行與失敗分別記錄。

按影響列出具體問題、重現條件、後果及檔案行號。沒有可行動的發現時，簡述已查核範圍與驗證缺口。
