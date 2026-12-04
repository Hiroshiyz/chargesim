# ClearChargingProfile 功能規格與驗收

## 範圍與目前狀態

Profile：Smart Charging。CALL 方向：CS → CP。專案範圍：相容性補充。本文件是實作與驗收依據草案，不代表 runtime 已完成；相容性補充項目須先確認啟用範圍。

未實作。Request 可選 id、connectorId、chargingProfilePurpose、stackLevel；Response status 為 Accepted／Unknown。

## 流程與責任

依規範定義的篩選與 id 優先語意清除 Profile，沒有篩選條件時處理全部適用 Profile。清除後重新計算有效限制，不能清除 Charger 的硬體額定功率；沒有匹配項目回 Unknown。

共同的連線世代、ID 配對、30 秒 CALL timeout、註冊 gate、錯誤與取消要求見 [共同協定](OCPP_PROTOCOL.md)。狀態由每樁 owner 提交，IO 與 codec 不修改 domain。尚未定義的分支不得自行填入產品預設值。

## 訊息範例

以下是測試資料與一組回覆範例，不表示所有情況均成功或設定已核准。欄位摘要不取代完整 schema。

```json
[
  2,
  "example-001",
  "ClearChargingProfile",
  {
    "id": 301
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
| CP-01 | 單 ID、組合條件與空條件清除各自符合範圍，不誤刪其他樁 Profile。 |
| CP-02 | 沒有匹配項目回 Unknown，清除生效後 MeterValues 使用重新計算的功率限制。 |

另須涵蓋 request／response 的必填、型別、枚舉、邊界值與非法 payload。時間測試用可控時鐘，網路測試用本機對端；上述案例尚不代表已有對應測試。

## 實作前待決事項

篩選優先序需以官方文字核對，與當前交易套用、持久化失敗的一致性。

參考：[功能盤點與來源](README.md)、[PRD](../PRD.md) §3、[OCPP 規則](../OCPP_RULES.md)。完整 wire 欄位與 Profile 行為仍須以 [OCA OCPP 1.6 套件及勘誤](https://openchargealliance.org/download-ocpp/) 核對。
