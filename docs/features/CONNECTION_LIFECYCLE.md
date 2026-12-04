# WebSocket 連線與每樁生命週期

## 狀態與範圍

未實作／PRD 必要。現有 `main.rs` 只有固定 JSON 解析示範，尚無 Tokio、WebSocket、Channel 或真實多樁啟動入口。此文件描述目標架構。

## 已確定的契約

- CP 作為 WebSocket client，識別放在連線 URL 路徑，協商 `ocpp1.6`，以文字訊框承載 JSON。
- PRD 指定 Security Profile 0／1；認證資料由設定提供，紀錄不得包含密碼。範例 `wss://` 的實際 TLS／認證組合需與測試 CSMS 確認。
- 每樁一個狀態 Task 管理註冊、connector、交易與 pending CALL；IO Task 只處理連線與讀寫。兩者以 Channel 通訊，不以 `Arc<Mutex<Charger>>` 共享可變狀態。
- 依 PRD，重連採 1、2、4… 秒的指數退避，上限 60 秒並加 jitter。同樁同時只能有一個有效連線；世代更換後隔離舊回覆與舊計時事件。
- 區分「網路重連」與「樁重啟」；Boot 行為依 [Boot 規格](BOOT_NOTIFICATION.md)。重連本身不能歸零電表或創造新交易。
- Ctrl+C 先停止接受新充電工作，依 [恢復規格](TRANSACTION_RECOVERY.md) 結束進行中交易，再收回 IO 與計時工作。關閉過程失敗必須可觀察。
- 預設最多 50 樁，依設定逐步啟動；PRD 範例 ramp-up 為每秒 5 樁，實際讀設定，不硬編碼。

## 驗收

| 編號 | 案例與預期 |
| --- | --- |
| CL-01 | 本機對端核對 URL identity、subprotocol、文字訊框；拒絕握手或認證失敗時不進入已註冊。 |
| CL-02 | 可控時鐘與固定 jitter seed 驗證退避、不重疊撥號、關閉時取消重試。 |
| CL-03 | 樁 A 斷線時樁 B 的 Heartbeat、交易、pending CALL 繼續正常運作。 |
| CL-04 | 斷線前 CALL 的回覆延遲到新連線後才抵達，不會改變新狀態。 |
| CL-05 | 滿載、通道關閉、寫入失敗與 Ctrl+C 不死鎖、不留下背景工作。 |

## 待決事項

Jitter 分布與成功後退避重置條件、TLS／Basic Auth 配置、ping／pong 與 idle 判定、有界佇列容量、關閉總期限。PRD 已定義 CALL timeout 30 秒與退避基數，無須重新決策。

參考：[共同協定](OCPP_PROTOCOL.md)、[PRD](../PRD.md) §3.2、§3.6、[OCPP 規則](../OCPP_RULES.md)。
