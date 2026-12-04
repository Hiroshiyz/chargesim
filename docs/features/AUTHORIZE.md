# Authorize 功能規格與驗收

## 範圍與目前狀態

Profile：Core。CALL 方向：CP → CS。專案範圍：PRD 必要。本文件是實作與驗收依據草案，不代表 runtime 已完成；相容性補充項目須先確認啟用範圍。

模型已實作／流程未實作。`src/ocpp/authorize.rs` 有 request／response、IdTagInfo、AuthorizationStatus、長度與時間驗證及 unit tests；`tests/ocpp_protocol.rs` 有回覆解析案例。

- Request 必填 `idTag`，最多 20 字元。Response 必填 `idTagInfo.status`，可選 `expiryDate`、`parentIdTag`（20 字元）。
- status 為 Accepted、Blocked、Expired、Invalid、ConcurrentTx。模型允許空字串，是否可從產品輸入送出須由業務層決定。

## 流程與責任

依 PRD，RFID／AutoCharge 插槍後進 Preparing，再送 Authorize；AutoCharge 使用已決定的 VID:+MAC，token 僅取自 tokens.csv。Accepted 使該次啟動具備進入 StartTransaction 的授權條件，不直接視為交易建立。拒絕時維持 Preparing，2 分鐘後拔槍；拔槍後才到的 Accepted 不得啟動交易。同一 idTag 同時充電的限制由 CSMS 判斷（[ADR-0002](../adr/0002-station-scope-and-charger-independence.md)）；任何非 Accepted 的 idTagInfo（含 `ConcurrentTx`）都走拒絕流程。App 流程另見 RemoteStartTransaction，不自行加上一筆 Authorize。

共同的連線世代、ID 配對、30 秒 CALL timeout、註冊 gate、錯誤與取消要求見 [共同協定](OCPP_PROTOCOL.md)。狀態由每樁 owner 提交，IO 與 codec 不修改 domain。尚未定義的分支不得自行填入產品預設值。

## 訊息範例

以下是測試資料與一組回覆範例，不表示所有情況均成功或設定已核准。欄位摘要不取代完整 schema。

```json
[
  2,
  "example-001",
  "Authorize",
  {
    "idTag": "SIM0000000001"
  }
]
```

```json
[
  3,
  "example-001",
  {
    "idTagInfo": {
      "status": "Accepted"
    }
  }
]
```

## 目標驗收案例

| 編號 | 案例與預期結果 |
| --- | --- |
| AU-01 | RFID 與 VID token 均來自測試卡池，Accepted 才進入 StartTransaction 流程。 |
| AU-02 | 四種非 Accepted 結果維持 Preparing，2 分鐘後依 PRD 拔槍；不產生交易。 |
| AU-03 | 授權等待時拔槍、逾時、重複回覆、跨槍重用 token，均不可誤開交易。 |

另須涵蓋 request／response 的必填、型別、枚舉、邊界值與非法 payload。時間測試用可控時鐘，網路測試用本機對端；上述案例尚不代表已有對應測試。

## 實作前待決事項

授權 expiryDate 判定、parentIdTag 使用、快取與離線授權不在 PRD 已定義範圍。跨樁 token 佔用已決定交由 CSMS 判斷（ADR-0002），不在此待決。

參考：[功能盤點與來源](README.md)、[PRD](../PRD.md) §3、[OCPP 規則](../OCPP_RULES.md)。完整 wire 欄位與 Profile 行為仍須以 [OCA OCPP 1.6 套件及勘誤](https://openchargealliance.org/download-ocpp/) 核對。
