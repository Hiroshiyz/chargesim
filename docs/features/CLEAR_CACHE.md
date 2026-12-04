# ClearCache 功能規格與驗收

## 範圍與目前狀態

Profile：Core。CALL 方向：CS → CP。專案範圍：相容性補充。本文件是實作與驗收依據草案，不代表 runtime 已完成；相容性補充項目須先確認啟用範圍。

未實作。Request 為 `{}`；Response status 為 Accepted／Rejected。此處清的是 Authorization Cache，不是 Local Authorization List。

## 流程與責任

若啟用授權快取，清除對應快取資料並保留本地授權名單、交易、tokens.csv 與電表。無快取能力時的回覆策略需先核對協定與產品宣告；尚未啟用此 action 時依共同契約處理。

共同的連線世代、ID 配對、30 秒 CALL timeout、註冊 gate、錯誤與取消要求見 [共同協定](OCPP_PROTOCOL.md)。狀態由每樁 owner 提交，IO 與 codec 不修改 domain。尚未定義的分支不得自行填入產品預設值。

## 訊息範例

以下是測試資料與一組回覆範例，不表示所有情況均成功或設定已核准。欄位摘要不取代完整 schema。

```json
[
  2,
  "example-001",
  "ClearCache",
  {}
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
| AC-01 | 清除成功後原快取授權不再命中，本地名單與進行中交易保持正確。 |
| AC-02 | 清除失敗回 Rejected，不回報成功；重複清除具一致結果。 |

另須涵蓋 request／response 的必填、型別、枚舉、邊界值與非法 payload。時間測試用可控時鐘，網路測試用本機對端；上述案例尚不代表已有對應測試。

## 實作前待決事項

是否支援快取、保存方式、無快取時的回覆與並行授權一致性。

參考：[功能盤點與來源](README.md)、[PRD](../PRD.md) §3、[OCPP 規則](../OCPP_RULES.md)。完整 wire 欄位與 Profile 行為仍須以 [OCA OCPP 1.6 套件及勘誤](https://openchargealliance.org/download-ocpp/) 核對。
