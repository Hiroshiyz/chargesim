# CancelReservation 功能規格與驗收

## 範圍與目前狀態

Profile：Reservation。CALL 方向：CS → CP。專案範圍：相容性補充。本文件是實作與驗收依據草案，不代表 runtime 已完成；相容性補充項目須先確認啟用範圍。

未實作。Request 必填 reservationId；Response status 為 Accepted／Rejected。

## 流程與責任

查找本樁仍有效的預約並原子釋放，撤銷有效期限 timer，依實際狀態送 StatusNotification。不取消另一樁預約或已經建立的交易。

共同的連線世代、ID 配對、30 秒 CALL timeout、註冊 gate、錯誤與取消要求見 [共同協定](OCPP_PROTOCOL.md)。狀態由每樁 owner 提交，IO 與 codec 不修改 domain。尚未定義的分支不得自行填入產品預設值。

## 訊息範例

以下是測試資料與一組回覆範例，不表示所有情況均成功或設定已核准。欄位摘要不取代完整 schema。

```json
[
  2,
  "example-001",
  "CancelReservation",
  {
    "reservationId": 201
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
| CR-01 | 有效預約取消後不再限制槍口，舊 expiry 事件不再次改狀態。 |
| CR-02 | 未知／已取消／已被交易消耗的預約走明確分支；與開始交易競態不影響新交易。 |

另須涵蓋 request／response 的必填、型別、枚舉、邊界值與非法 payload。時間測試用可控時鐘，網路測試用本機對端；上述案例尚不代表已有對應測試。

## 實作前待決事項

重複取消的業務回覆、取消與開始同時抵達的事件優先序。

參考：[功能盤點與來源](README.md)、[PRD](../PRD.md) §3、[OCPP 規則](../OCPP_RULES.md)。完整 wire 欄位與 Profile 行為仍須以 [OCA OCPP 1.6 套件及勘誤](https://openchargealliance.org/download-ocpp/) 核對。
