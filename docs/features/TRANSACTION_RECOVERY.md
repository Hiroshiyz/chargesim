# 交易持久化、斷線與重啟恢復

## 狀態與範圍

未實作／PRD 必要。`Charger` 的電表目前只存在記憶體；尚無 state_file、交易模型或啟動恢復入口。此功能串接 StartTransaction、MeterValues、StopTransaction、Reset 及連線生命週期。

## PRD 已確定的行為

- `state_file` 保存電表讀數、未結束交易、每樁私鑰；重啟後沿用，不歸零、不重新產生金鑰。
- 啟動發現上次未結束交易時，補送 StopTransaction，reason=Reboot。
- Ctrl+C 先結束進行中交易，再關閉連線。
- 同一 idTag 同時充電的限制由 CSMS 判斷（[ADR-0002](../adr/0002-station-scope-and-charger-independence.md)），恢復流程不需跨樁協調。
- 重複啟動沿用相同 SIM 樁 ID；不清空測試環境資料、不提供刪除功能。

## 資料與流程契約

每樁 owner 持有 runtime 狀態，持久化層負責一致的檔案快照與錯誤回報。資料至少能辨認 schema 版本、Charge Point、connector、電表、啟動請求狀態、已取得的 transactionId、idTag、開始快照，以及待停止的結束快照。金鑰格式見 [簽章規格](SIGNED_METER_VALUES.md)。確切檔案結構在實作前決定，不在文件中虛構現有型別。

恢復順序為讀取並驗證保存資料、建立每樁狀態、完成允許發送的註冊流程，再排程應補送的交易訊息。Boot gate 之前不送舊交易請求。網路重連不等於重啟，不能僅因 reconnect 就為仍在進行的交易送 reason=Reboot。

處理至少四種情境，避免統一套用「重送上一筆」：

| 保存情境 | 恢復需求 |
| --- | --- |
| Start 尚未送出 | 不把本地意圖視為 CS 已建立交易；是否重新啟動依產品規則 |
| Start 已送出但回覆遺失 | 可能已在 CS 建立交易，且本地缺 transactionId；必須有核准的對帳／恢復政策 |
| 已知 transactionId、上次仍在充電 | 依 PRD 補 StopTransaction(reason=Reboot)，保留電表及交易關聯 |
| Stop 已送出但回覆未確認 | 保留已固定的 meterStop、時間、reason 與簽章，不重新計算一筆不同的結束資料；補送方式待決 |

StopTransaction 必須帶 transactionId；若 Start 回覆遺失，不可虛構 ID 來滿足「補送停止」。交易保存與 wire 回覆之間存在失敗窗口，需要在實作時定義提交與重試界線。CALL ID 不是交易識別，也不是 CS 已保證的冪等鍵。

正常關閉需停止接受新交易、固定停止快照、保存、排程 Stop，再清理 Task。當網路不可用或 CS 永不回覆時，是否等待、何時結束程序與保留哪些工作必須依已核准的關閉期限執行。

## 目標驗收

| 編號 | 案例與預期結果 |
| --- | --- |
| TR-01 | 寫入固定電表與金鑰後重啟，讀數接續且公鑰相同，不新增另一個樁 ID。 |
| TR-02 | 兩樁有未結束交易，Boot gate 解除後各補正確交易的 Reboot Stop；一樁註冊失敗不阻塞另一樁。 |
| TR-03 | Start 回覆遺失、Stop 回覆遺失各走不同恢復分支；不虛構 transactionId、不改寫已固定的停止快照。 |
| TR-04 | 保存中斷、壞檔案、版本不相容與寫入失敗可觀察，不靜默用空狀態覆蓋原資料。 |
| TR-05 | Ctrl+C 與拔槍／RemoteStop 同時發生只固定一筆結束結果；離線關閉仍保留可恢復紀錄。 |

## 待決事項

state_file schema、寫入頻率及原子提交方式、壞檔與版本遷移策略、電表每槍／整樁歸屬、交易重送與 CS 去重契約、未知 transactionId 的對帳方式、離線是否繼續充電、停止補送上限、關閉總期限與金鑰保護方式。PRD 規定保存與補送的目的，但未定義這些細節。

參考：[PRD](../PRD.md) §3.1、§3.6、[共同協定](OCPP_PROTOCOL.md)、[連線生命週期](CONNECTION_LIFECYCLE.md)。
