# TriggerMessage 功能規格與驗收

## 範圍與目前狀態

Profile：Remote Trigger。CALL 方向：CS → CP。專案範圍：PRD 必要。本文件是實作與驗收依據草案，不代表 runtime 已完成；相容性補充項目須先確認啟用範圍。

未實作。Request 必填 requestedMessage，可選 connectorId；requestedMessage 為 BootNotification、DiagnosticsStatusNotification、FirmwareStatusNotification、Heartbeat、MeterValues、StatusNotification。Response status 為 Accepted／Rejected／NotImplemented。

## 流程與責任

判斷 requestedMessage 的能力、註冊狀態與 connector 範圍。先回覆觸發命令，再由排程送出被觸發 action 的新 CALL；兩者各用自己的 ID。已支援 TriggerMessage 但尚未實作某個 requestedMessage 時回覆 NotImplemented status；這和整個 action 未支援時的 CALLERROR 不同。Pending 的允許觸發分支依 Boot 規則，Rejected 仍不得回覆。

共同的連線世代、ID 配對、30 秒 CALL timeout、註冊 gate、錯誤與取消要求見 [共同協定](OCPP_PROTOCOL.md)。狀態由每樁 owner 提交，IO 與 codec 不修改 domain。尚未定義的分支不得自行填入產品預設值。

## 訊息範例

以下是測試資料與一組回覆範例，不表示所有情況均成功或設定已核准。欄位摘要不取代完整 schema。

```json
[
  2,
  "example-001",
  "TriggerMessage",
  {
    "requestedMessage": "Heartbeat"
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
| TM-01 | 要求 Heartbeat 或 StatusNotification 後先收到 Accepted，再收到新 ID 的正確 CALL。 |
| TM-02 | 未實作 requestedMessage 回 NotImplemented，不送假資料；非法枚舉走 payload 錯誤。 |
| TM-03 | 指定槍口、整樁範圍、Pending／Rejected 與已有 CALL 等待時均遵守 gate 與序列排程。 |

另須涵蓋 request／response 的必填、型別、枚舉、邊界值與非法 payload。時間測試用可控時鐘，網路測試用本機對端；上述案例尚不代表已有對應測試。

## 實作前待決事項

各 requestedMessage 的 connector 範圍、觸發 MeterValues 的取樣內容、回覆後觸發失敗的觀察方式。

參考：[功能盤點與來源](README.md)、[PRD](../PRD.md) §3、[OCPP 規則](../OCPP_RULES.md)。完整 wire 欄位與 Profile 行為仍須以 [OCA OCPP 1.6 套件及勘誤](https://openchargealliance.org/download-ocpp/) 核對。
