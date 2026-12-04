# RemoteStopTransaction 功能規格與驗收

## 範圍與目前狀態

Profile：Core。CALL 方向：CS → CP。專案範圍：PRD 必要。本文件是實作與驗收依據草案，不代表 runtime 已完成；相容性補充項目須先確認啟用範圍。

未實作。Request 必填 transactionId；Response status 為 Accepted／Rejected。

## 流程與責任

從當前樁的有效交易查找 transactionId，接受後走共用停止入口，StopTransaction 使用 reason=Remote。回覆命令與完成停止分別追蹤；命令 Accepted 不代表 StopTransaction 已送達 CS。不得用別樁同 ID 的交易完成本樁命令。

共同的連線世代、ID 配對、30 秒 CALL timeout、註冊 gate、錯誤與取消要求見 [共同協定](OCPP_PROTOCOL.md)。狀態由每樁 owner 提交，IO 與 codec 不修改 domain。尚未定義的分支不得自行填入產品預設值。

## 訊息範例

以下是測試資料與一組回覆範例，不表示所有情況均成功或設定已核准。欄位摘要不取代完整 schema。

```json
[
  2,
  "example-001",
  "RemoteStopTransaction",
  {
    "transactionId": 101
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
| RT-01 | 有效交易回 Accepted，固定結束讀數並送出 reason=Remote 的 StopTransaction。 |
| RT-02 | 未知、已結束或屬於別樁的交易不停止目前充電；依契約回 Rejected。 |
| RT-03 | 與本地停止／拔槍競態時只結束一次，保留命令回覆與停止回覆各自的 ID。 |

另須涵蓋 request／response 的必填、型別、枚舉、邊界值與非法 payload。時間測試用可控時鐘，網路測試用本機對端；上述案例尚不代表已有對應測試。

## 實作前待決事項

已在 stopping 狀態的重複命令回覆、停止失敗後可重試條件。

參考：[功能盤點與來源](README.md)、[PRD](../PRD.md) §3、[OCPP 規則](../OCPP_RULES.md)。完整 wire 欄位與 Profile 行為仍須以 [OCA OCPP 1.6 套件及勘誤](https://openchargealliance.org/download-ocpp/) 核對。
