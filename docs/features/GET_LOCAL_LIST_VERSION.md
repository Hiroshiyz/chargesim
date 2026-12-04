# GetLocalListVersion 功能規格與驗收

## 範圍與目前狀態

Profile：Local Auth List Management。CALL 方向：CS → CP。專案範圍：相容性補充。本文件是實作與驗收依據草案，不代表 runtime 已完成；相容性補充項目須先確認啟用範圍。

未實作。Request 為 `{}`；Response 必填 listVersion（整數）。沒有名單時使用版本 0；不支援 local list 時使用 -1，完整規則實作前核對適用規範。

## 流程與責任

從每樁 owner 管理的 local authorization list 快照取版本；與 SendLocalList 的原子更新一致。此名單與 tokens.csv（模擬輸入卡池）、Authorization Cache 分開管理。

共同的連線世代、ID 配對、30 秒 CALL timeout、註冊 gate、錯誤與取消要求見 [共同協定](OCPP_PROTOCOL.md)。狀態由每樁 owner 提交，IO 與 codec 不修改 domain。尚未定義的分支不得自行填入產品預設值。

## 訊息範例

以下是測試資料與一組回覆範例，不表示所有情況均成功或設定已核准。欄位摘要不取代完整 schema。

```json
[
  2,
  "example-001",
  "GetLocalListVersion",
  {}
]
```

```json
[
  3,
  "example-001",
  {
    "listVersion": 0
  }
]
```

## 目標驗收案例

| 編號 | 案例與預期結果 |
| --- | --- |
| LV-01 | 無名單、已更新與未支援的情況回傳相符版本。 |
| LV-02 | SendLocalList 失敗不改版號；重啟後版本與名單內容一致。 |

另須涵蓋 request／response 的必填、型別、枚舉、邊界值與非法 payload。時間測試用可控時鐘，網路測試用本機對端；上述案例尚不代表已有對應測試。

## 實作前待決事項

是否啟用 local list、持久化與容量、線上授權／本地授權優先序。

參考：[功能盤點與來源](README.md)、[PRD](../PRD.md) §3、[OCPP 規則](../OCPP_RULES.md)。完整 wire 欄位與 Profile 行為仍須以 [OCA OCPP 1.6 套件及勘誤](https://openchargealliance.org/download-ocpp/) 核對。
