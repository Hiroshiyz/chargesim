# GetCompositeSchedule 功能規格與驗收

## 範圍與目前狀態

Profile：Smart Charging。CALL 方向：CS → CP。專案範圍：相容性補充。本文件是實作與驗收依據草案，不代表 runtime 已完成；相容性補充項目須先確認啟用範圍。

未實作。Request 必填 connectorId、duration（秒），可選 chargingRateUnit；Response 必填 status（Accepted／Rejected），可選 connectorId、scheduleStart、chargingSchedule。

## 流程與責任

查詢指定範圍的有效合成排程，與實際功率限制使用同一個已核准演算法。不能只回最後寫入 Profile；需要考慮適用 Profile、stackLevel、有效時間與硬體限制。拒絕時不附造假的成功排程。

共同的連線世代、ID 配對、30 秒 CALL timeout、註冊 gate、錯誤與取消要求見 [共同協定](OCPP_PROTOCOL.md)。狀態由每樁 owner 提交，IO 與 codec 不修改 domain。尚未定義的分支不得自行填入產品預設值。

## 訊息範例

以下是測試資料與一組回覆範例，不表示所有情況均成功或設定已核准。欄位摘要不取代完整 schema。

```json
[
  2,
  "example-001",
  "GetCompositeSchedule",
  {
    "connectorId": 1,
    "duration": 60,
    "chargingRateUnit": "W"
  }
]
```

```json
[
  3,
  "example-001",
  {
    "status": "Accepted",
    "connectorId": 1,
    "scheduleStart": "2026-12-04T00:00:00Z",
    "chargingSchedule": {
      "duration": 60,
      "chargingRateUnit": "W",
      "chargingSchedulePeriod": [
        {
          "startPeriod": 0,
          "limit": 60000
        }
      ]
    }
  }
]
```

## 目標驗收案例

| 編號 | 案例與預期結果 |
| --- | --- |
| CS-01 | 固定 Profile 與時間查詢合成排程，預測限制與實際 domain 限制一致。 |
| CS-02 | 非法 duration、未知 connector、不支援單位與無法計算時有明確拒絕結果。 |

另須涵蓋 request／response 的必填、型別、枚舉、邊界值與非法 payload。時間測試用可控時鐘，網路測試用本機對端；上述案例尚不代表已有對應測試。

## 實作前待決事項

可查 duration 上限、預設單位、connectorId=0 範圍、相數換算與完整合成演算法。

參考：[功能盤點與來源](README.md)、[PRD](../PRD.md) §3、[OCPP 規則](../OCPP_RULES.md)。完整 wire 欄位與 Profile 行為仍須以 [OCA OCPP 1.6 套件及勘誤](https://openchargealliance.org/download-ocpp/) 核對。
