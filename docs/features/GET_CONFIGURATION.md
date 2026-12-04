# GetConfiguration 功能規格與驗收

## 範圍與目前狀態

Profile：Core。CALL 方向：CS → CP。專案範圍：PRD 必要。本文件是實作與驗收依據草案，不代表 runtime 已完成；相容性補充項目須先確認啟用範圍。

未實作。Request 可選 key 字串陣列；Response 可選 configurationKey 陣列與 unknownKey 陣列。configurationKey 每筆必填 key、readonly，可選 value，value 為字串。

## 流程與責任

查詢每樁設定快照，省略 key 時回支援的設定集合；查詢未知 key 放入 unknownKey。與 ChangeConfiguration 共用 registry，不能回傳尚未接入行為的假設定。至少追蹤本期 HeartbeatInterval、MeterValueSampleInterval、NumberOfConnectors、SupportedFeatureProfiles；完整 Core key 支援範圍另依官方清單核對。敏感認證設定不可經此任意讀出。

共同的連線世代、ID 配對、30 秒 CALL timeout、註冊 gate、錯誤與取消要求見 [共同協定](OCPP_PROTOCOL.md)。狀態由每樁 owner 提交，IO 與 codec 不修改 domain。尚未定義的分支不得自行填入產品預設值。

## 訊息範例

以下是測試資料與一組回覆範例，不表示所有情況均成功或設定已核准。欄位摘要不取代完整 schema。

```json
[
  2,
  "example-001",
  "GetConfiguration",
  {
    "key": [
      "HeartbeatInterval"
    ]
  }
]
```

```json
[
  3,
  "example-001",
  {
    "configurationKey": [
      {
        "key": "HeartbeatInterval",
        "readonly": false,
        "value": "300"
      }
    ]
  }
]
```

## 目標驗收案例

| 編號 | 案例與預期結果 |
| --- | --- |
| GC-01 | 省略 key 與指定已知 key 均回正確字串值及 readonly；未知 key 另列。 |
| GC-02 | 不同樁具有不同 connector 數與 interval 時查詢不混用。 |
| GC-03 | 修改可寫 key 後查詢結果與 runtime 生效值一致，Profile 宣告只含完成能力。 |

另須涵蓋 request／response 的必填、型別、枚舉、邊界值與非法 payload。時間測試用可控時鐘，網路測試用本機對端；上述案例尚不代表已有對應測試。

## 實作前待決事項

支援 key 完整清單、空 key 陣列語意、每次查詢上限與未提供 value 的條件。

參考：[功能盤點與來源](README.md)、[PRD](../PRD.md) §3、[OCPP 規則](../OCPP_RULES.md)。完整 wire 欄位與 Profile 行為仍須以 [OCA OCPP 1.6 套件及勘誤](https://openchargealliance.org/download-ocpp/) 核對。
