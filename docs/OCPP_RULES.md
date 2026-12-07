# OCPP 1.6J 規則

本文件整理所有 action 共用的協定規則。逐 action 的欄位與流程見 [features/](features/README.md)；codec 現況與 runtime 契約見 [OCPP_PROTOCOL](features/OCPP_PROTOCOL.md)。

## 規則來源與優先序

1. OCA 的 OCPP 1.6、OCPP-J 1.6、JSON schema 與適用勘誤：協定的硬性要求。
2. [ADR](adr/README.md) 與 [PRD](PRD.md)：在協定允許的選項內做產品決定。
3. 功能規格（`docs/features/`）：逐 action 的流程與驗收。
4. 現有實作：只提供相容性線索。

產品決定不得違反協定的 SHALL／SHALL NOT。現有實作與上層來源衝突時，記錄具體差異並向維護者確認。

AI 只能實作有來源的業務決定。缺少充電、授權、離線交易、重試上限或其他產品規則時，列出待決事項並先完成獨立部分。測試使用的數值只在測試中生效。

**核對狀態**：本文件中標示「須核對」的項目是依記憶整理，尚未逐條比對 OCA 原文，實作前必須以官方規格確認。

### 規範用語

| 本文件用語 | OCA 原文 | 意義 |
| --- | --- | --- |
| 必須／不得 | SHALL／SHALL NOT（MUST） | 硬性要求，違反即不符合協定 |
| 應／不應 | SHOULD／SHOULD NOT | 預設遵守；偏離時必須有記錄的理由 |
| 可 | MAY | 選項，由 PRD／ADR 決定是否採用 |

## WebSocket 與連線

- 充電樁是 WebSocket client，Central System 是 server。握手時以 `Sec-WebSocket-Protocol: ocpp1.6` 協商子協定，以 WebSocket 文字訊框傳輸 OCPP JSON。
- 充電樁識別放在連線 URL 路徑的最後一段（`{csms_url}/{chargePointId}`）。識別中的特殊字元須 URL 編碼（須核對 OCPP-J §3.1.1）。
- Server 未同意 `ocpp1.6` 時，握手回應不帶子協定並關閉連線；充電樁不得在未協商成功的連線上送 OCPP 訊息。
- WebSocket ping／pong 屬傳輸層，不受 OCPP 註冊狀態與 CALL 排隊限制。

### Security Profile

| Profile | 傳輸 | 充電樁認證 | 本專案 |
| --- | --- | --- | --- |
| 0 | `ws://` | 無 | 已實作 |
| 1 | `ws://` | HTTP Basic Auth（username = Charge Point ID，password = AuthorizationKey） | 尚未實作 |
| 2 | `wss://`（TLS，server 憑證） | HTTP Basic Auth | 預計支援 `wss://`，尚未實作 |
| 3 | `wss://`（TLS，雙向憑證） | client 憑證 | 範圍外 |

Profile 定義來自 OCPP 1.6 Security Whitepaper（須核對版本與細節）。紀錄與錯誤訊息不得包含 AuthorizationKey。

## 訊框

- CALL 為 `[2, id, action, payload]`，CALLRESULT 為 `[3, id, payload]`，CALLERROR 為 `[4, id, errorCode, errorDescription, errorDetails]`。payload 與 errorDetails 為 JSON 物件；無資料時用 `{}`。
- 同一傳送方在同一連線上發出的每個 CALL 使用不同的字串 ID，長度上限 36。CALLRESULT／CALLERROR 必須沿用原 CALL 的 ID。CALLRESULT 不帶 action，接收方以原 CALL 判定 action 並驗證 payload。
- 收到 CALLRESULT 或 CALLERROR 時不得再回覆任何訊息。
- 驗證訊框長度、型別、欄位與枚舉值。無法配對的回覆不得改變註冊或交易狀態。
- 同一傳送方不應在上一個 CALL 收到回覆或逾時前送出下一個 CALL（PRD：逾時 30 秒）。這個限制只約束**自己發起**的 CALL：等待期間仍必須能回覆對方的 CALL，Channel 排程與 WebSocket 控制訊框也不受影響。
- 所有 timestamp 使用 UTC，格式為 RFC 3339／ISO 8601（建議帶 `Z`）。

### CALLERROR 錯誤碼

OCPP-J 1.6 §4.2.3 定義的 errorCode（須核對完整定義）：

| errorCode | 使用時機 |
| --- | --- |
| `NotImplemented` | action 未知或未實作。PRD：未支援的 action 一律回這個 |
| `NotSupported` | action 已知但本實作不支援 |
| `InternalError` | 接收方處理時發生內部錯誤 |
| `ProtocolError` | payload 不完整 |
| `SecurityError` | 安全問題導致無法完成 |
| `FormationViolation` | payload 語法錯誤或不符合 PDU 結構 |
| `PropertyConstraintViolation` | 語法正確，但欄位值不合法 |
| `OccurenceConstraintViolation` | 語法正確，但欄位出現次數違反限制（OCA 原文拼法） |
| `TypeConstraintViolation` | 語法正確，但欄位型別錯誤 |
| `GenericError` | 其他錯誤 |

錯誤分類原則：

- **傳輸失敗**（斷線、寫入失敗、逾時）：不是 OCPP 回覆，由連線與恢復流程處理。
- **協定失敗**（CALLERROR、格式錯誤）：記錄 action、message ID 與錯誤碼；不視為業務拒絕。
- **合法業務結果**（`Rejected`、`Blocked`、`NotSupported` 狀態值等）：屬 CALLRESULT，依 action 規格處理。BootNotification 的 `Rejected` 屬於這類。

`OcppError` 各變體對應哪個 errorCode、無法取出合法 ID 的壞訊框如何處置，仍待決（見 [OCPP_PROTOCOL](features/OCPP_PROTOCOL.md)）。

## 啟動與註冊

- 每次啟動或重啟後送出 BootNotification。首次取得 `Accepted` 或 `Pending` 前，充電樁不得送出其他 OCPP 請求，包含先前留存的請求。
- `Accepted` 的 `interval` 為 Heartbeat 間隔，`currentTime` 可用於協定時鐘同步。`Pending` 與 `Rejected` 的 `interval` 為下一次 BootNotification 的最短等待秒數；值為 0 時，採用專案核准的避免洪泛等待策略。
- `Pending` 期間維持連線，依協定回覆可處理的 Central System 查詢或設定請求。除 BootNotification 重試及協定允許的 `TriggerMessage` 行為外，暫停充電樁主動請求。此狀態下 Central System 不應發送遠端啟停交易請求。
- `Rejected` 的等待期間不得送出任何 OCPP 訊息，且不得回覆 Central System 主動發出的訊息。
- 連線重建與樁重啟是不同事件。OCPP-J 1.6 §5.4 建議僅重連且 BootNotification 內容未變時，不因重連本身送 BootNotification。重連不得縮短仍有效的註冊重試期限。

詳細案例見 [BootNotification 功能規格](features/BOOT_NOTIFICATION.md)。

## Connector 狀態

- `connectorId = 0` 代表整支充電樁（主控制器），從 1 開始為實體 connector。connector 0 只使用 `Available`、`Unavailable`、`Faulted`（須核對）。
- `ChargePointStatus` 共 9 個值：`Available`、`Preparing`、`Charging`、`SuspendedEVSE`、`SuspendedEV`、`Finishing`、`Reserved`、`Unavailable`、`Faulted`。PRD §3.3 只使用其中一部分；未列入的狀態在 PRD 定義轉換規則前不得自行產生。
- StatusNotification 的 `errorCode` 為必填，非故障時用 `NoError`。`ChargePointErrorCode`：`ConnectorLockFailure`、`EVCommunicationError`、`GroundFailure`、`HighTemperature`、`InternalError`、`LocalListConflict`、`NoError`、`OtherError`、`OverCurrentFailure`、`OverVoltage`、`PowerMeterFailure`、`PowerSwitchFailure`、`ReaderFailure`、`ResetFailure`、`UnderVoltage`、`WeakSignal`。
- 狀態改變時送 StatusNotification；`MinimumStatusDuration` 設定可抑制短暫狀態（可選，須核對）。

## 授權與交易識別

- `idTag` 為 CiString20（最多 20 字元），比對不分大小寫。
- `IdTagInfo.status`：`Accepted`、`Blocked`、`Expired`、`Invalid`、`ConcurrentTx`。依 [ADR-0002](adr/0002-station-scope-and-charger-independence.md)，非 `Accepted` 一律視為授權失敗；跨樁同時充電由 CSMS 以 `ConcurrentTx` 判斷。
- `transactionId` 由 CSMS 在 StartTransaction.conf 分配；充電樁不得自行虛構。CALL message ID 不是交易識別。
- StartTransaction.conf 的 `idTagInfo` 非 `Accepted` 時，依 `StopTransactionOnInvalidId` 設定決定停止交易或只停止供電（須核對細節）；PRD 尚未決定預設值。

## Transaction-related messages

OCPP 1.6 對交易相關訊息有特別的送達要求（須核對主規格對應章節）：

- 範圍：StartTransaction、StopTransaction，以及帶 `transactionId` 的 MeterValues。
- 充電樁應保證這些訊息最終送達且**依產生順序**送出；離線時排隊，連線恢復且註冊允許後再送。
- 收到 CALLERROR 或逾時時，依 `TransactionMessageAttempts`（嘗試次數）與 `TransactionMessageRetryInterval`（每次重試等待遞增）重試；用盡次數後的處置依規格。預設值待決（PRD §7）。
- 重送必須使用保存時固定的內容（meterStop、timestamp、reason、簽章），不得重新計算。
- 交易訊息的排隊仍受 Boot 註冊 gate 約束。

離線交易與重啟恢復的產品規則見 [交易恢復](features/TRANSACTION_RECOVERY.md)。

## Configuration

- GetConfiguration 未帶 `key` 時回傳全部支援的 key；不認得的 key 放進 `unknownKey`。
- ChangeConfiguration 回 `Accepted`、`Rejected`、`RebootRequired` 或 `NotSupported`。唯讀 key 回 `Rejected`；不認得的 key 回 `NotSupported`。
- Core Profile 有一組必備的設定 key（例如 `HeartbeatInterval`、`MeterValueSampleInterval`、`MeterValuesSampledData`、`ConnectionTimeOut`、`NumberOfConnectors`），完整清單須核對主規格 §9。
- `SupportedFeatureProfiles` 只能列出真正完成的 Profile。

## 參考資料

- [OCA 的規格、JSON schema 及勘誤下載入口](https://openchargealliance.org/download-ocpp/)
- [OCPP 1.6 主規格 §4.2、§6.3、§6.4](https://downloads.regulations.gov/FHWA-2022-0008-0403/attachment_6.pdf#page=37)
- [OCPP-J 1.6 §3、§4 的 WebSocket 與訊框規格](https://downloads.regulations.gov/FHWA-2022-0008-0403/attachment_1.pdf#page=9)
