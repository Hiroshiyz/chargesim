# UnlockConnector 功能規格與驗收

## 範圍與目前狀態

Profile：Core。CALL 方向：CS → CP。專案範圍：PRD 必要。本文件是實作與驗收依據草案，不代表 runtime 已完成；相容性補充項目須先確認啟用範圍。

未實作。Request 必填 connectorId；Response status 為 Unlocked／UnlockFailed／NotSupported。

## 流程與責任

驗證槍口與鎖定能力，再由 owner 執行解鎖事件。模擬器沒有實體鎖，需以明確的模擬狀態表示成功或失敗。若影響進行中交易，走共用停止流程；不能把 Unlocked 當作交易已獲 CS 確認。

共同的連線世代、ID 配對、30 秒 CALL timeout、註冊 gate、錯誤與取消要求見 [共同協定](OCPP_PROTOCOL.md)。狀態由每樁 owner 提交，IO 與 codec 不修改 domain。尚未定義的分支不得自行填入產品預設值。

## 訊息範例

以下是測試資料與一組回覆範例，不表示所有情況均成功或設定已核准。欄位摘要不取代完整 schema。

```json
[
  2,
  "example-001",
  "UnlockConnector",
  {
    "connectorId": 1
  }
]
```

```json
[
  3,
  "example-001",
  {
    "status": "Unlocked"
  }
]
```

## 目標驗收案例

| 編號 | 案例與預期結果 |
| --- | --- |
| UC-01 | 支援鎖定的有效槍口成功解鎖並回 Unlocked；可注入失敗驗證 UnlockFailed。 |
| UC-02 | 不支援鎖定時回 NotSupported，不假造解鎖狀態。 |
| UC-03 | 交易中解鎖、重複命令與未知槍口按政策處理，不重複停止交易。 |

另須涵蓋 request／response 的必填、型別、枚舉、邊界值與非法 payload。時間測試用可控時鐘，網路測試用本機對端；上述案例尚不代表已有對應測試。

## 實作前待決事項

各 connector_type 的鎖定能力、交易中解鎖的停止 reason 與時序、非法 connector 的錯誤映射。

參考：[功能盤點與來源](README.md)、[PRD](../PRD.md) §3、[OCPP 規則](../OCPP_RULES.md)。完整 wire 欄位與 Profile 行為仍須以 [OCA OCPP 1.6 套件及勘誤](https://openchargealliance.org/download-ocpp/) 核對。
