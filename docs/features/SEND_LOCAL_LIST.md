# SendLocalList 功能規格與驗收

## 範圍與目前狀態

Profile：Local Auth List Management。CALL 方向：CS → CP。專案範圍：相容性補充。本文件是實作與驗收依據草案，不代表 runtime 已完成；相容性補充項目須先確認啟用範圍。

未實作。Request 必填 listVersion、updateType（Full／Differential）；可選 localAuthorizationList。每筆包含 idTag，可選 idTagInfo；Differential 內省略 idTagInfo 可表示刪除。Response status 為 Accepted／Failed／NotSupported／VersionMismatch。

## 流程與責任

完整驗證版本、容量與每筆 IdTagInfo 後一次提交。Full 與 Differential 的取代／合併／刪除語意分開實作，任何錯誤不留下部分更新。不得改寫輸入 tokens.csv 或把 local list 當授權快取。

共同的連線世代、ID 配對、30 秒 CALL timeout、註冊 gate、錯誤與取消要求見 [共同協定](OCPP_PROTOCOL.md)。狀態由每樁 owner 提交，IO 與 codec 不修改 domain。尚未定義的分支不得自行填入產品預設值。

## 訊息範例

以下是測試資料與一組回覆範例，不表示所有情況均成功或設定已核准。欄位摘要不取代完整 schema。

```json
[
  2,
  "example-001",
  "SendLocalList",
  {
    "listVersion": 1,
    "updateType": "Full",
    "localAuthorizationList": [
      {
        "idTag": "SIM0000000001",
        "idTagInfo": {
          "status": "Accepted"
        }
      }
    ]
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
| LL-01 | Full 建立名單後 Differential 新增、修改、刪除皆能以版本及內容驗證。 |
| LL-02 | 版本錯誤、超量、壞 entry 與保存失敗不部分提交，回覆正確 status。 |

另須涵蓋 request／response 的必填、型別、枚舉、邊界值與非法 payload。時間測試用可控時鐘，網路測試用本機對端；上述案例尚不代表已有對應測試。

## 實作前待決事項

支援容量、版本遞進、空名單語意、重複 idTag 與離線授權策略。

參考：[功能盤點與來源](README.md)、[PRD](../PRD.md) §3、[OCPP 規則](../OCPP_RULES.md)。完整 wire 欄位與 Profile 行為仍須以 [OCA OCPP 1.6 套件及勘誤](https://openchargealliance.org/download-ocpp/) 核對。
