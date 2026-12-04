# StopTransaction 功能規格與驗收

## 範圍與目前狀態

Profile：Core。CALL 方向：CP → CS。專案範圍：PRD 必要。本文件是實作與驗收依據草案，不代表 runtime 已完成；相容性補充項目須先確認啟用範圍。

未實作。

- Request 必填 meterStop（Wh 整數）、timestamp、transactionId；可選 idTag、reason、transactionData。Request 沒有 connectorId，須從本地交易紀錄找槍口。
- Response 可有 idTagInfo；`{}` 也是合法回覆。reason 依 schema 枚舉，PRD 使用 Local、Remote、EVDisconnected、Reboot。

## 流程與責任

本地停止、遠端停止、拔槍或重啟恢復收斂到同一交易結束入口。停止能量累加並固定 meterStop 與結束時間；meterStop 不小於 meterStart。依 PRD 進 Finishing，拔槍後 Available；回覆完成與拔槍是分開事件。配對回覆前保留待結束紀錄，不能只因 socket 寫入成功就刪除。開始／結束簽章可放 transactionData。

共同的連線世代、ID 配對、30 秒 CALL timeout、註冊 gate、錯誤與取消要求見 [共同協定](OCPP_PROTOCOL.md)。狀態由每樁 owner 提交，IO 與 codec 不修改 domain。尚未定義的分支不得自行填入產品預設值。

## 訊息範例

以下是測試資料與一組回覆範例，不表示所有情況均成功或設定已核准。欄位摘要不取代完整 schema。

```json
[
  2,
  "example-001",
  "StopTransaction",
  {
    "transactionId": 101,
    "meterStop": 2000,
    "timestamp": "2026-12-04T00:01:00Z",
    "reason": "Local"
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
| SP-01 | 四種 PRD reason 均可追溯到正確交易；電量差為 meterStop-meterStart。 |
| SP-02 | 同時收到 RemoteStop、拔槍、Ctrl+C，只固定一次結束快照，不重複累加或建立第二次停止。 |
| SP-03 | 空回覆與帶 idTagInfo 回覆皆可完成；逾時或重啟後待補送紀錄仍存在，舊回覆不結束新交易。 |

另須涵蓋 request／response 的必填、型別、枚舉、邊界值與非法 payload。時間測試用可控時鐘，網路測試用本機對端；上述案例尚不代表已有對應測試。

## 實作前待決事項

重送與去重政策、回覆拒絕資訊的處置、離線停止保存期限、無已知 transactionId 時的處理。

參考：[功能盤點與來源](README.md)、[PRD](../PRD.md) §3、[OCPP 規則](../OCPP_RULES.md)。完整 wire 欄位與 Profile 行為仍須以 [OCA OCPP 1.6 套件及勘誤](https://openchargealliance.org/download-ocpp/) 核對。
