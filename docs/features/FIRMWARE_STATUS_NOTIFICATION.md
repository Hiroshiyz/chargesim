# FirmwareStatusNotification 功能規格與驗收

## 範圍與目前狀態

Profile：Firmware Management。CALL 方向：CP → CS。專案範圍：相容性補充。本文件是實作與驗收依據草案，不代表 runtime 已完成；相容性補充項目須先確認啟用範圍。

未實作。Request status 為 Downloaded／DownloadFailed／Downloading／Idle／InstallationFailed／Installing／Installed；Response 為 `{}`。

## 流程與責任

由目前韌體工作產生對應狀態。Download 完成與安裝完成不同，不能省略失敗結果或無條件送 Installed。與 TriggerMessage、重啟後 Boot 的 firmwareVersion 保持一致。

共同的連線世代、ID 配對、30 秒 CALL timeout、註冊 gate、錯誤與取消要求見 [共同協定](OCPP_PROTOCOL.md)。狀態由每樁 owner 提交，IO 與 codec 不修改 domain。尚未定義的分支不得自行填入產品預設值。

## 訊息範例

以下是測試資料與一組回覆範例，不表示所有情況均成功或設定已核准。欄位摘要不取代完整 schema。

```json
[
  2,
  "example-001",
  "FirmwareStatusNotification",
  {
    "status": "Downloaded"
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
| FS-01 | 正常模擬下載／安裝及兩類失敗各回報對應狀態。 |
| FS-02 | 舊工作通知不改變新工作狀態，斷線／重啟後狀態與 firmwareVersion 一致。 |

另須涵蓋 request／response 的必填、型別、枚舉、邊界值與非法 payload。時間測試用可控時鐘，網路測試用本機對端；上述案例尚不代表已有對應測試。

## 實作前待決事項

重啟前後通知持久化、Idle 回報時點與重送政策。

參考：[功能盤點與來源](README.md)、[PRD](../PRD.md) §3、[OCPP 規則](../OCPP_RULES.md)。完整 wire 欄位與 Profile 行為仍須以 [OCA OCPP 1.6 套件及勘誤](https://openchargealliance.org/download-ocpp/) 核對。
