# ChangeConfiguration 功能規格與驗收

## 範圍與目前狀態

Profile：Core。CALL 方向：CS → CP。專案範圍：PRD 必要。本文件是實作與驗收依據草案，不代表 runtime 已完成；相容性補充項目須先確認啟用範圍。

未實作。Request 必填 key、value（字串）；Response status 為 Accepted／Rejected／RebootRequired／NotSupported。

## 流程與責任

與 GetConfiguration 使用相同 registry 驗證 key、readonly 與值域。確認可套用後由 owner 更新設定與對應排程；若需重啟，回 RebootRequired，不暗中自動 reset。未知 key 回 NotSupported，無效值或唯讀設定走 Rejected。更新 Heartbeat／MeterValues 時要撤銷舊 timer。

共同的連線世代、ID 配對、30 秒 CALL timeout、註冊 gate、錯誤與取消要求見 [共同協定](OCPP_PROTOCOL.md)。狀態由每樁 owner 提交，IO 與 codec 不修改 domain。尚未定義的分支不得自行填入產品預設值。

## 訊息範例

以下是測試資料與一組回覆範例，不表示所有情況均成功或設定已核准。欄位摘要不取代完整 schema。

```json
[
  2,
  "example-001",
  "ChangeConfiguration",
  {
    "key": "MeterValueSampleInterval",
    "value": "60"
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
| CC-01 | 可寫 key 合法修改後查詢一致，相關排程只留一份。 |
| CC-02 | 非法數值、負 interval、唯讀 key 與未知 key 不改變狀態，回正確結果。 |
| CC-03 | RebootRequired 設定於核准時點生效；保存失敗不回報已完成修改。 |

另須涵蓋 request／response 的必填、型別、枚舉、邊界值與非法 payload。時間測試用可控時鐘，網路測試用本機對端；上述案例尚不代表已有對應測試。

## 實作前待決事項

各 key 值域、是否持久化、需重啟 key 清單、與 Boot 回傳 Heartbeat interval 的優先順序。

參考：[功能盤點與來源](README.md)、[PRD](../PRD.md) §3、[OCPP 規則](../OCPP_RULES.md)。完整 wire 欄位與 Profile 行為仍須以 [OCA OCPP 1.6 套件及勘誤](https://openchargealliance.org/download-ocpp/) 核對。
