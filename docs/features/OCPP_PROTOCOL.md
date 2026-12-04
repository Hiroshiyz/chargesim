# OCPP-J 訊框、模型與請求配對

## 目前狀態

`message.rs`、`parser.rs`、`types.rs`、`error.rs` 已實作純同步 codec；沒有 action dispatcher、請求佇列或網路。此文件區分現有 API 與後續 runtime 契約。

## 現有 API 與驗證邊界

- `parse_ocpp_message(&str)` 回傳擁有資料的 `OcppMessage`，支援 CALL、CALLRESULT、CALLERROR。
- `parse_ocpp_response<T: DeserializeOwned>(&str, expected_message_id)` 只解析 CALLRESULT；CALL 與 CALLERROR 會回 `InvalidMessageType`，不是成功回覆的另一種 payload。
- 訊框分別有 4／3／5 個元素；ID 為字串且最多 36 字元；payload 與 errorDetails 必須是 object。
- CALL 的 action、CALLERROR 的 errorCode 目前都是一般 `String`；codec 未驗證是否為已知 action 或標準錯誤碼，也未檢查 ID 唯一性。
- 四個 action 模型使用 camelCase、拒絕未知欄位、拒絕陣列冒充物件；optional 欄位缺席為 `None`，明確傳 `null` 會拒絕。字串上限以字元計數，序列化與反序列化皆檢查。
- `Timestamp` 驗證 RFC 3339 並保留原始字串；不是排程時鐘。Boot `interval` 與 Status `connectorId` 為 `i64`，模型不額外拒絕負值，runtime 必須依用途驗證。
- 現有 `OcppError`：InvalidJson、InvalidMessageFormat、InvalidMessageType、InvalidMessageId、MissingPayload、InvalidPayload。`MissingPayload` 目前沒有實際產生路徑。這些 Rust 錯誤尚未映射成 wire CALLERROR。

## 後續共同契約

所有 action 文件繼承以下要求；新增模型也需測試型別、必填欄位、枚舉、字串與集合限制，完整限制依對應 OCA schema。

1. 每樁狀態 Task 擁有 pending CALL、原 action、ID、連線世代、期限及業務上下文。同樁同時只送一筆 CALL，依 PRD 逾時 **30 秒**；不同樁獨立。回覆與 WebSocket 控制訊框不排在等待中的 CALL 後方。
2. CALLRESULT 不帶 action，必須先用 pending 紀錄找出 response 型別，再解析 payload。只有有效連線與 ID 可以提交狀態；舊、重複或未知回覆不能完成另一筆請求。
3. CALLERROR 與合法的 Rejected／Blocked／NotSupported 等業務回覆分開。清理已結束 pending，保留 action、樁 ID、連線與錯誤分類供觀察。
4. 依 PRD，未支援 action 回 `NotImplemented`；已知 action 內不支援的功能，依該 action 的回覆契約處理。格式／欄位錯誤需建立對標準 CALLERROR 的明確映射，不能一律當成業務 Rejected。無法取出合法 ID 時的處置仍待決。
5. 發送、回覆與錯誤處理皆受 Boot 註冊 gate 約束，尤其 Rejected 等待期不得因通用錯誤 handler 而送出 OCPP 訊息。參見 [Boot](BOOT_NOTIFICATION.md)。
6. Domain 狀態由單一擁有者改變，codec 不更新交易或電表。整體架構見 [ARCHITECTURE](../ARCHITECTURE.md)。

## 驗收

| 編號 | 案例與預期 |
| --- | --- |
| OP-01 | 三類訊框 round trip；錯誤長度、型別、非物件 payload、超長 ID 被拒絕。已有模型層測試，runtime 路由仍待測。 |
| OP-02 | ID 正確但連線世代過期、重複回覆、未知 ID 均不變更狀態；兩樁使用相同 ID 不互相配對。 |
| OP-03 | 第一筆 CALL 等待時第二筆排隊；回覆或 30 秒逾時後才推進，期間仍可處理入站 CALL、關閉及取消。 |
| OP-04 | 未支援 action 回正確 ID 的 NotImplemented；合法業務拒絕保持 CALLRESULT；註冊 Rejected gate 優先。 |
| OP-05 | 模型無法解析時不提交業務狀態；錯誤、逾時及取消不會讓 pending 永久卡住。 |

## 待決事項

錯誤碼映射細節、無合法 ID 的壞訊框處置、佇列容量與滿載政策、每種 action 逾時後能否重試及重試上限。不得把重新送出非冪等交易 CALL 當成預設。

參考：[OCPP_RULES](../OCPP_RULES.md)、[OCA 規範入口](https://openchargealliance.org/download-ocpp/)。
