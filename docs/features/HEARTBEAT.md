# Heartbeat 功能規格與驗收

## 範圍與目前狀態

Profile：Core。CALL 方向：CP → CS。專案範圍：PRD 必要。本文件是實作與驗收依據草案，不代表 runtime 已完成；相容性補充項目須先確認啟用範圍。

模型與流程已實作（`src/charger/session.rs`）。`src/ocpp/heartbeat.rs` 有 request／response、空物件與 Timestamp 驗證，並有 unit tests；`tests/ocpp_protocol.rs` 驗證泛型回覆解析。

- Request 必須為 `{}`；Response 必填 `currentTime`，使用既有 `Timestamp`。
- 未知欄位、null、非物件 request 及缺時區時間會被模型拒絕。

## 流程與責任

Accepted Boot 後由每樁 Task 啟用 Heartbeat，使用 Boot 回傳的 interval；PRD 設定範例 300 秒不能覆蓋伺服器核准值。Heartbeat 與其他 CALL 共用序列排程，不能在上一筆 CALL 尚未完成時直接寫入 socket。有效回覆的 currentTime 交給協定時鐘，不修改 OS 時鐘或單調排程時鐘。斷線及關閉撤銷失效 timer，Pending／Rejected 依 Boot gate 限制發送。

共同的連線世代、ID 配對、30 秒 CALL timeout、註冊 gate、錯誤與取消要求見 [共同協定](OCPP_PROTOCOL.md)。狀態由每樁 owner 提交，IO 與 codec 不修改 domain。尚未定義的分支不得自行填入產品預設值。

## 訊息範例

以下是測試資料與一組回覆範例，不表示所有情況均成功或設定已核准。欄位摘要不取代完整 schema。

```json
[
  2,
  "example-001",
  "Heartbeat",
  {}
]
```

```json
[
  3,
  "example-001",
  {
    "currentTime": "2026-12-04T00:00:00Z"
  }
]
```

## 目標驗收案例

| 編號 | 案例與預期結果 |
| --- | --- |
| HB-01 | Boot Accepted 且 interval=60；可控時間到期後觀察 Heartbeat，回覆配對且僅更新該樁協定時鐘。 |
| HB-02 | 另一筆 CALL 等待中到期；Heartbeat 經排程送出，不造成同樁兩筆 outstanding CALL。 |
| HB-03 | 錯 ID、壞時間、舊連線回覆、重複 timer 均不重複提交；斷線與關閉後無殘留發送。 |

另須涵蓋 request／response 的必填、型別、枚舉、邊界值與非法 payload。時間測試用可控時鐘，網路測試用本機對端；上述案例尚不代表已有對應測試。

## 實作前待決事項

其他 OCPP 流量是否延後 Heartbeat（目前不延後）。已決定：interval=0 使用設定檔的 `heartbeat_interval`；協定時鐘只記錄與 CSMS 的時間差。

參考：[功能盤點與來源](README.md)、[PRD](../PRD.md) §3、[OCPP 規則](../OCPP_RULES.md)。完整 wire 欄位與 Profile 行為仍須以 [OCA OCPP 1.6 套件及勘誤](https://openchargealliance.org/download-ocpp/) 核對。
