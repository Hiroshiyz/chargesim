# SetChargingProfile 功能規格與驗收

## 範圍與目前狀態

Profile：Smart Charging。CALL 方向：CS → CP。專案範圍：相容性補充。本文件是實作與驗收依據草案，不代表 runtime 已完成；相容性補充項目須先確認啟用範圍。

未實作。Request 必填 connectorId、csChargingProfiles；Response status 為 Accepted／Rejected／NotSupported。Profile 必要核心欄位為 chargingProfileId、stackLevel、chargingProfilePurpose、chargingProfileKind、chargingSchedule；其餘 transactionId、有效時間、recurrencyKind 等依 schema 與用途。

chargingSchedule 包含 chargingRateUnit 與 chargingSchedulePeriod；每段含 startPeriod、limit，可選 numberPhases。

## 流程與責任

先驗證 connector、Profile purpose（ChargePointMaxProfile／TxDefaultProfile／TxProfile）、kind（Absolute／Recurring／Relative）、交易關聯、時間與單位，再保存並由 domain 使用有效限制。與 RemoteStart 附帶 Profile 使用相同驗證入口。不能用現有單一 max_power_kw 冒充堆疊／時段演算法，也不能在未定義安培換算時直接把 A 當 kW。

共同的連線世代、ID 配對、30 秒 CALL timeout、註冊 gate、錯誤與取消要求見 [共同協定](OCPP_PROTOCOL.md)。狀態由每樁 owner 提交，IO 與 codec 不修改 domain。尚未定義的分支不得自行填入產品預設值。

## 訊息範例

以下是測試資料與一組回覆範例，不表示所有情況均成功或設定已核准。欄位摘要不取代完整 schema。

```json
[
  2,
  "example-001",
  "SetChargingProfile",
  {
    "connectorId": 1,
    "csChargingProfiles": {
      "chargingProfileId": 301,
      "stackLevel": 0,
      "chargingProfilePurpose": "TxDefaultProfile",
      "chargingProfileKind": "Absolute",
      "chargingSchedule": {
        "startSchedule": "2026-12-04T00:00:00Z",
        "chargingRateUnit": "W",
        "chargingSchedulePeriod": [
          {
            "startPeriod": 0,
            "limit": 60000
          }
        ]
      }
    }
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
| SC-01 | 合法 Profile 在指定時間與範圍生效；不同 stackLevel 與 purpose 以核准演算法組合。 |
| SC-02 | 錯誤交易、非法範圍、無序時段與不支援單位不修改既有 Profile。 |
| SC-03 | 功率受硬體上限與有效 Profile 約束，排程切換可用可控時間驗證。 |

另須涵蓋 request／response 的必填、型別、枚舉、邊界值與非法 payload。時間測試用可控時鐘，網路測試用本機對端；上述案例尚不代表已有對應測試。

## 實作前待決事項

本期支援 purpose／kind／單位、堆疊合成、跨槍分配、相數電壓與 A/W 換算、持久化；需先核對完整 Smart Charging 規範。

參考：[功能盤點與來源](README.md)、[PRD](../PRD.md) §3、[OCPP 規則](../OCPP_RULES.md)。完整 wire 欄位與 Profile 行為仍須以 [OCA OCPP 1.6 套件及勘誤](https://openchargealliance.org/download-ocpp/) 核對。
