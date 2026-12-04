# DataTransfer 功能規格與驗收

## 範圍與目前狀態

Profile：Core。CALL 方向：CP ↔ CS。專案範圍：相容性補充。本文件是實作與驗收依據草案，不代表 runtime 已完成；相容性補充項目須先確認啟用範圍。

未實作。Request 必填 vendorId；可選 messageId、data（字串）。Response 必填 status（Accepted／Rejected／UnknownMessageId／UnknownVendorId），可選 data（字串）。

## 流程與責任

以 vendorId 與 messageId 路由核准擴充。未知廠商與未知子訊息使用對應業務結果；不能把 data 當任意可執行程式，也不把標準 action 改裝成未定義擴充。雙向 CALL 共用各自的 pending 與回覆路由。

共同的連線世代、ID 配對、30 秒 CALL timeout、註冊 gate、錯誤與取消要求見 [共同協定](OCPP_PROTOCOL.md)。狀態由每樁 owner 提交，IO 與 codec 不修改 domain。尚未定義的分支不得自行填入產品預設值。

## 訊息範例

以下是測試資料與一組回覆範例，不表示所有情況均成功或設定已核准。欄位摘要不取代完整 schema。

```json
[
  2,
  "example-001",
  "DataTransfer",
  {
    "vendorId": "SIM",
    "messageId": "example"
  }
]
```

```json
[
  3,
  "example-001",
  {
    "status": "UnknownVendorId"
  }
]
```

## 目標驗收案例

| 編號 | 案例與預期結果 |
| --- | --- |
| DT-01 | 已註冊 vendor/message 正確回覆；未知 vendor 與 message 分別回對應 status。 |
| DT-02 | data 若承載 JSON，外層仍為字串；壞資料不改變業務狀態，兩個方向不混用 ID。 |

另須涵蓋 request／response 的必填、型別、枚舉、邊界值與非法 payload。時間測試用可控時鐘，網路測試用本機對端；上述案例尚不代表已有對應測試。

## 實作前待決事項

本期是否有擴充需求、vendor/message 清單與 payload 契約；Eichrecht 預設依 PRD 走 SignedData，不自行改用 DataTransfer。

參考：[功能盤點與來源](README.md)、[PRD](../PRD.md) §3、[OCPP 規則](../OCPP_RULES.md)。完整 wire 欄位與 Profile 行為仍須以 [OCA OCPP 1.6 套件及勘誤](https://openchargealliance.org/download-ocpp/) 核對。
