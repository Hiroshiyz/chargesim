# 0001. 每樁狀態 Task 與 IO Task 分離

- 狀態：Accepted
- 日期：2026-12-04

## 背景

原 PRD §3.8 寫「每支樁是一個 tokio task，自己擁有狀態與 WebSocket」。樁需要在斷線時以指數退避重連，並在重連後隔離舊連線的回覆與計時事件；同時要能在不建立真實網路的情況下測試狀態轉移。

## 決策

每支樁由兩個 Task 組成：

- **狀態 Task**：唯一擁有該樁的註冊狀態、connector、交易、pending CALL 與業務計時。依序消費事件，執行所有 OCPP 與業務決策。
- **IO Task**：擁有 WebSocket，處理握手、讀寫、控制訊框與重連撥號。它只回報入站訊息、連線建立／中斷、寫入失敗，不做業務判斷。

兩者以有界 Channel 溝通。每次連線建立分配新的連線世代，狀態 Task 以世代與 message ID 判斷回覆是否仍有效。

## 後果

- 重連不會重建狀態擁有者，也不會產生第二份狀態。
- 狀態 Task 可用假的 IO 端（Channel）做單元與協定測試；IO Task 可用本機 WebSocket 對端獨立測試。
- 需要明確定義兩個 Channel 的訊息型別、滿載與關閉行為，並防止雙向互等造成死鎖（見 [ARCHITECTURE](../ARCHITECTURE.md)）。
- 每樁 Task 數量加倍；50 支樁約 100 個 Task，對 tokio 不構成負擔。

## 考慮過的替代方案

- **單一 Task 以 `tokio::select!` 同時處理 WebSocket 與狀態**：結構較少，但重連、退避與業務邏輯混在同一迴圈，測試必須帶入網路。未採用。
