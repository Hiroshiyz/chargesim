# MeterValues 功能規格與驗收

## 範圍與目前狀態

Profile：Core。CALL 方向：CP → CS。專案範圍：PRD 必要。本文件是實作與驗收依據草案，不代表 runtime 已完成；相容性補充項目須先確認啟用範圍。

未實作。

- Request 必填 connectorId、meterValue 陣列；可選 transactionId。每筆 meterValue 有 timestamp 與 sampledValue；每個 sampledValue 必填 value（字串），其餘 context、format、measurand、phase、location、unit 依 schema。
- Response 為 `{}`。PRD 至少包含 Energy.Active.Import.Register（Wh）、Power.Active.Import（W）、SoC（Percent）；顯示的 % 不直接當成 wire unit。

## 流程與責任

以 domain 電表快照產生樣本；Wh 持續遞增且不因交易切換或重啟歸零，W 與 max_power_kw 的 kW 明確換算。交易資料使用該槍有效 transactionId。依設定 meter_value_interval（PRD 範例 60 秒）排程，與其他 CALL 序列化。現有 Charger 能量累加只是一個雛形，不能自行推導電池 SoC 或充電曲線。簽章樣本見 SIGNED_METER_VALUES。

共同的連線世代、ID 配對、30 秒 CALL timeout、註冊 gate、錯誤與取消要求見 [共同協定](OCPP_PROTOCOL.md)。狀態由每樁 owner 提交，IO 與 codec 不修改 domain。尚未定義的分支不得自行填入產品預設值。

## 訊息範例

以下是測試資料與一組回覆範例，不表示所有情況均成功或設定已核准。欄位摘要不取代完整 schema。

```json
[
  2,
  "example-001",
  "MeterValues",
  {
    "connectorId": 1,
    "transactionId": 101,
    "meterValue": [
      {
        "timestamp": "2026-12-04T00:01:00Z",
        "sampledValue": [
          {
            "value": "2000",
            "measurand": "Energy.Active.Import.Register",
            "unit": "Wh"
          },
          {
            "value": "60000",
            "measurand": "Power.Active.Import",
            "unit": "W"
          },
          {
            "value": "50",
            "measurand": "SoC",
            "unit": "Percent"
          }
        ]
      }
    ]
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
| MV-01 | 固定電量、功率與 SoC 快照產生三種正確單位，value 全為字串，時間與 transactionId 正確。 |
| MV-02 | 兩槍同時取樣不混用累積讀數或交易；電表跨重啟保持單調。 |
| MV-03 | 排程延遲、斷線、無有效交易與停止競態依政策處理；非法數值不得序列化送出。 |

另須涵蓋 request／response 的必填、型別、枚舉、邊界值與非法 payload。時間測試用可控時鐘，網路測試用本機對端；上述案例尚不代表已有對應測試。

## 實作前待決事項

電表屬整樁或每槍、取樣與送出時序、SoC／充電曲線、停止前最後樣本、離線佇列與補送政策。

參考：[功能盤點與來源](README.md)、[PRD](../PRD.md) §3、[OCPP 規則](../OCPP_RULES.md)。完整 wire 欄位與 Profile 行為仍須以 [OCA OCPP 1.6 套件及勘誤](https://openchargealliance.org/download-ocpp/) 核對。
