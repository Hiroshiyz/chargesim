# RemoteStartTransaction 功能規格與驗收

## 範圍與目前狀態

Profile：Core。CALL 方向：CS → CP。專案範圍：PRD 必要。本文件是實作與驗收依據草案，不代表 runtime 已完成；相容性補充項目須先確認啟用範圍。

未實作。

- Request 必填 idTag；可選 connectorId、chargingProfile。Response status 為 Accepted／Rejected。
- Accepted 表示接受遠端啟動命令，StartTransaction 的 CALLRESULT 才提供 transactionId；兩者不可混淆。

## 流程與責任

PRD App 模式先插槍進 Preparing，等待此命令，5 分鐘內未收到則拔槍。每樁 Task 驗證目標槍口、token 與目前狀態，接受後走同一 StartTransaction 入口，不讓入站 handler 直接修改 Charger。遵守註冊 gate。AuthorizeRemoteTxRequests 與附帶 chargingProfile 必須按已實作能力處理，不能忽略 profile 後仍宣稱套用成功。

共同的連線世代、ID 配對、30 秒 CALL timeout、註冊 gate、錯誤與取消要求見 [共同協定](OCPP_PROTOCOL.md)。狀態由每樁 owner 提交，IO 與 codec 不修改 domain。尚未定義的分支不得自行填入產品預設值。

## 訊息範例

以下是測試資料與一組回覆範例，不表示所有情況均成功或設定已核准。欄位摘要不取代完整 schema。

```json
[
  2,
  "example-001",
  "RemoteStartTransaction",
  {
    "connectorId": 1,
    "idTag": "APP-SIM-0001"
  }
]
```

```json
[
  3,
  "example-001",
  {
    "status": "Accepted"
  }
]
```

## 目標驗收案例

| 編號 | 案例與預期結果 |
| --- | --- |
| RS-01 | App 模式指定已插槍的槍口，回覆同 ID Accepted，之後送一筆 StartTransaction；兩筆訊息角色清楚。 |
| RS-02 | 不存在／忙碌／不可用槍口、重複 token、註冊限制下不誤啟動；5 分鐘超時後不接受失效等待。 |
| RS-03 | 省略 connectorId、多槍候選及不支援 profile 走明確分支；重複命令不建立同槍第二筆交易。 |

另須涵蓋 request／response 的必填、型別、枚舉、邊界值與非法 payload。時間測試用可控時鐘，網路測試用本機對端；上述案例尚不代表已有對應測試。

## 實作前待決事項

省略 connectorId 的選槍方式、未插槍時是否接受、遠端啟動的額外授權設定及充電 profile 支援邊界。

參考：[功能盤點與來源](README.md)、[PRD](../PRD.md) §3、[OCPP 規則](../OCPP_RULES.md)。完整 wire 欄位與 Profile 行為仍須以 [OCA OCPP 1.6 套件及勘誤](https://openchargealliance.org/download-ocpp/) 核對。
