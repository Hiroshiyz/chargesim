# StartTransaction 功能規格與驗收

## 範圍與目前狀態

Profile：Core。CALL 方向：CP → CS。專案範圍：PRD 必要。本文件是實作與驗收依據草案，不代表 runtime 已完成；相容性補充項目須先確認啟用範圍。

未實作；尚無 payload 模型或交易 owner。

- Request 必填 connectorId、idTag、meterStart（Wh 整數）、timestamp；可選 reservationId。
- Response 必填 transactionId 與 idTagInfo；沿用 Authorize 的 IdTagInfo 型別。transactionId 由 CS 分配，不能以 CALL ID 代替。

## 流程與責任

依三種啟動入口確認插槍、可用槍口與授權前置條件，擷取持續累加的電表起值送出請求。每槍最多一筆有效交易。配對回覆後記錄 CS transactionId 與授權結果，再按核准流程提交 Charging；授權未接受不得當成成功充電。發送前後的持久化紀錄由恢復規格定義，避免在回覆遺失時盲目建立第二筆交易。

共同的連線世代、ID 配對、30 秒 CALL timeout、註冊 gate、錯誤與取消要求見 [共同協定](OCPP_PROTOCOL.md)。狀態由每樁 owner 提交，IO 與 codec 不修改 domain。尚未定義的分支不得自行填入產品預設值。

## 訊息範例

以下是測試資料與一組回覆範例，不表示所有情況均成功或設定已核准。欄位摘要不取代完整 schema。

```json
[
  2,
  "example-001",
  "StartTransaction",
  {
    "connectorId": 1,
    "idTag": "SIM0000000001",
    "meterStart": 1000,
    "timestamp": "2026-12-04T00:00:00Z"
  }
]
```

```json
[
  3,
  "example-001",
  {
    "transactionId": 101,
    "idTagInfo": {
      "status": "Accepted"
    }
  }
]
```

## 目標驗收案例

| 編號 | 案例與預期結果 |
| --- | --- |
| ST-01 | 以固定 meterStart 與時間建立交易；CS 回傳 transactionId 後後續 MeterValues／StopTransaction 使用相同值。 |
| ST-02 | 不存在槍口、同槍重複啟動、token 已佔用或未授權時不建立另一筆交易。 |
| ST-03 | idTagInfo 非 Accepted、逾時、斷線及拔槍競態均有明確結果；不因重送回覆重建交易。 |

另須涵蓋 request／response 的必填、型別、枚舉、邊界值與非法 payload。時間測試用可控時鐘，網路測試用本機對端；上述案例尚不代表已有對應測試。

## 實作前待決事項

非 Accepted 開始回覆的結束處理、請求送出後回覆遺失的恢復策略、pending start 期間拔槍，以及可用電表範圍。

參考：[功能盤點與來源](README.md)、[PRD](../PRD.md) §3、[OCPP 規則](../OCPP_RULES.md)。完整 wire 欄位與 Profile 行為仍須以 [OCA OCPP 1.6 套件及勘誤](https://openchargealliance.org/download-ocpp/) 核對。
