# StatusNotification 功能規格與驗收

## 範圍與目前狀態

Profile：Core。CALL 方向：CP → CS。專案範圍：PRD 必要。本文件是實作與驗收依據草案，不代表 runtime 已完成；相容性補充項目須先確認啟用範圍。

模型已實作；Available、Preparing、Faulted 的流程已實作（`src/charger/session.rs`），其餘狀態隨交易功能加入。`src/ocpp/status_notification.rs` 有 request／空 response、9 種狀態、16 種 errorCode 與 unit tests；協定整合測試在 `tests/ocpp_protocol.rs`。

- Request 必填 `connectorId`、`errorCode`、`status`；可選 `info`（50 字元）、`timestamp`、`vendorId`（255）、`vendorErrorCode`（50）。Response 為 `{}`。
- 狀態：Available、Preparing、Charging、SuspendedEVSE、SuspendedEV、Finishing、Reserved、Unavailable、Faulted。Rust 的 SuspendedEvse／SuspendedEv 序列化為協定名稱。
- connectorId 模型為 i64；執行時區分 0（整樁）與 1 起算的槍口，拒絕負數或不存在槍口。

## 流程與責任

每樁 Task 將已提交的 domain 狀態轉成通知，不讓 codec 決定狀態轉移。現有 `charger.rs::ChargeStatus` 只有五種狀態，不能直接當成完整 OCPP 狀態機；依 PRD 補 SuspendedEV 的轉移，其餘狀態由對應功能決定。connectorId=0 的合法整樁狀態需獨立驗證。正常狀態使用 NoError；Faulted 的原因由實際模擬事件提供。通知受註冊 gate 與 CALL 排程控制，回覆 `{}` 不代表可以回退已提交的本地狀態。

共同的連線世代、ID 配對、30 秒 CALL timeout、註冊 gate、錯誤與取消要求見 [共同協定](OCPP_PROTOCOL.md)。狀態由每樁 owner 提交，IO 與 codec 不修改 domain。尚未定義的分支不得自行填入產品預設值。

## 訊息範例

以下是測試資料與一組回覆範例，不表示所有情況均成功或設定已核准。欄位摘要不取代完整 schema。

```json
[
  2,
  "example-001",
  "StatusNotification",
  {
    "connectorId": 1,
    "errorCode": "NoError",
    "status": "Available"
  }
]
```

```json
[
  3,
  "example-001",
  {}
]
```

## 目標驗收案例

| 編號 | 案例與預期結果 |
| --- | --- |
| SN-01 | Boot 成功後送出既有槍口狀態；插槍、授權、交易開始、停止與拔槍依 domain 事件發送一致通知。 |
| SN-02 | 兩槍狀態分開；整樁 0 不可誤記為某槍的 Charging。 |
| SN-03 | 未知枚舉、超長欄位、負數與不存在槍口在各自驗證層被拒絕；故障與恢復不產生不合法轉移。 |

另須涵蓋 request／response 的必填、型別、枚舉、邊界值與非法 payload。時間測試用可控時鐘，網路測試用本機對端；上述案例尚不代表已有對應測試。

## 實作前待決事項

MinimumStatusDuration 的支援方式、逾時或 CALLERROR 後是否重送（目前不重送）、domain 到九種協定狀態的完整映射。已決定：只通知與上次送出不同的狀態；等待期間或斷線期間的多次變化合併成最新狀態，未確認就斷線的通知在重連後補送。

參考：[功能盤點與來源](README.md)、[PRD](../PRD.md) §3、[OCPP 規則](../OCPP_RULES.md)。完整 wire 欄位與 Profile 行為仍須以 [OCA OCPP 1.6 套件及勘誤](https://openchargealliance.org/download-ocpp/) 核對。
