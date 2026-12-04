# DiagnosticsStatusNotification 功能規格與驗收

## 範圍與目前狀態

Profile：Firmware Management。CALL 方向：CP → CS。專案範圍：相容性補充。本文件是實作與驗收依據草案，不代表 runtime 已完成；相容性補充項目須先確認啟用範圍。

未實作。Request status 為 Idle／Uploaded／UploadFailed／Uploading；Response 為 `{}`。

## 流程與責任

由診斷工作真實進度或核准的模擬事件產生通知，不由 GetDiagnostics 的接收結果直接推導 Uploaded。受註冊 gate 與 CALL 序列排程控制，可供 TriggerMessage 查詢目前狀態。

共同的連線世代、ID 配對、30 秒 CALL timeout、註冊 gate、錯誤與取消要求見 [共同協定](OCPP_PROTOCOL.md)。狀態由每樁 owner 提交，IO 與 codec 不修改 domain。尚未定義的分支不得自行填入產品預設值。

## 訊息範例

以下是測試資料與一組回覆範例，不表示所有情況均成功或設定已核准。欄位摘要不取代完整 schema。

```json
[
  2,
  "example-001",
  "DiagnosticsStatusNotification",
  {
    "status": "Uploading"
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
| DS-01 | 診斷開始、成功與失敗各產生對應狀態；空回覆完成正確 pending。 |
| DS-02 | 過期工作事件不覆寫新工作進度，未有工作時的觸發通知依核准規則回覆。 |

另須涵蓋 request／response 的必填、型別、枚舉、邊界值與非法 payload。時間測試用可控時鐘，網路測試用本機對端；上述案例尚不代表已有對應測試。

## 實作前待決事項

初始 Idle、斷線進度補送、工作 ID 與去重方式。

參考：[功能盤點與來源](README.md)、[PRD](../PRD.md) §3、[OCPP 規則](../OCPP_RULES.md)。完整 wire 欄位與 Profile 行為仍須以 [OCA OCPP 1.6 套件及勘誤](https://openchargealliance.org/download-ocpp/) 核對。
