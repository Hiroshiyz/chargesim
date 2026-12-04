# ChangeAvailability 功能規格與驗收

## 範圍與目前狀態

Profile：Core。CALL 方向：CS → CP。專案範圍：PRD 必要。本文件是實作與驗收依據草案，不代表 runtime 已完成；相容性補充項目須先確認啟用範圍。

未實作。Request 必填 connectorId、type（Operative／Inoperative）；Response status 為 Accepted／Rejected／Scheduled。connectorId=0 表示整樁範圍。

## 流程與責任

將可用性意圖交給每樁 owner。Accepted 表示可立即套用，Scheduled 表示需等現有交易結束才能套用，Rejected 表示無法接受。停用中的槍不可開新交易；既有交易不能因單純收到命令就擅自終止。實際狀態變化產生 StatusNotification。

共同的連線世代、ID 配對、30 秒 CALL timeout、註冊 gate、錯誤與取消要求見 [共同協定](OCPP_PROTOCOL.md)。狀態由每樁 owner 提交，IO 與 codec 不修改 domain。尚未定義的分支不得自行填入產品預設值。

## 訊息範例

以下是測試資料與一組回覆範例，不表示所有情況均成功或設定已核准。欄位摘要不取代完整 schema。

```json
[
  2,
  "example-001",
  "ChangeAvailability",
  {
    "connectorId": 1,
    "type": "Inoperative"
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
| CA-01 | 閒置槍設 Inoperative 後 Unavailable，恢復 Operative 後按實際插槍狀態通知。 |
| CA-02 | 使用中的槍走延後套用分支；結束交易後只套用一次，不插入新交易。 |
| CA-03 | connectorId=0 影響本樁所有適用槍口；負數、未知槍口及反向命令有明確結果。 |
| CA-04 | 已是要求的可用性時回 Accepted，不送 StatusNotification。 |
| CA-05 | Scheduled 期間收到相反命令，以最後一次為準；交易結束後只套用最終結果。 |
| CA-06 | Preparing 中收到 Inoperative：之後才到的 Authorize Accepted 或 RemoteStart 不啟動交易。 |
| CA-07 | Faulted 時收到 Inoperative：故障排除後進入 Unavailable。 |
| CA-08 | Inoperative 後重啟：從 state_file 恢復為 Unavailable；RemoteStart 指定該槍回 Rejected。 |

另須涵蓋 request／response 的必填、型別、枚舉、邊界值與非法 payload。時間測試用可控時鐘，網路測試用本機對端；上述案例尚不代表已有對應測試。

## 已決定的規則

可用性持久化、Scheduled 期間的覆蓋規則（以最後一次命令為準）、connectorId=0 的部分套用、Preparing 與 Faulted 時的處置，見 [PRD](../PRD.md) §3.3「可用性」。

## 實作前待決事項

無。實作時以 OCA 原文核對可用性持久化要求。

參考：[功能盤點與來源](README.md)、[PRD](../PRD.md) §3、[OCPP 規則](../OCPP_RULES.md)。完整 wire 欄位與 Profile 行為仍須以 [OCA OCPP 1.6 套件及勘誤](https://openchargealliance.org/download-ocpp/) 核對。
