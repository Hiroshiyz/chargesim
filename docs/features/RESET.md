# Reset 功能規格與驗收

## 範圍與目前狀態

Profile：Core。CALL 方向：CS → CP。專案範圍：PRD 必要。本文件是實作與驗收依據草案，不代表 runtime 已完成；相容性補充項目須先確認啟用範圍。

未實作。Request type 為 Soft／Hard；Response status 為 Accepted／Rejected。

## 流程與責任

每樁 Task 判斷可否接受重啟，先安排命令回覆，再執行重啟生命週期。重啟需使舊 timer／pending 失效並重新 Boot；電表與未完成交易依恢復規格保存。Soft 與 Hard 的交易停止語意需分別定義，不能直接等同斷線或直接殺掉整個多樁程序。

共同的連線世代、ID 配對、30 秒 CALL timeout、註冊 gate、錯誤與取消要求見 [共同協定](OCPP_PROTOCOL.md)。狀態由每樁 owner 提交，IO 與 codec 不修改 domain。尚未定義的分支不得自行填入產品預設值。

## 訊息範例

以下是測試資料與一組回覆範例，不表示所有情況均成功或設定已核准。欄位摘要不取代完整 schema。

```json
[
  2,
  "example-001",
  "Reset",
  {
    "type": "Soft"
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
| RE-01 | 兩種 reset 各有可觀察流程，回覆與新 Boot 屬於不同連線／ID 生命週期。 |
| RE-02 | 樁 A reset 不影響樁 B；保留電表、金鑰與待恢復交易。 |
| RE-03 | 重啟過程的重複命令、寫回失敗、仍在交易與關閉競態依核准政策處理。 |

另須涵蓋 request／response 的必填、型別、枚舉、邊界值與非法 payload。時間測試用可控時鐘，網路測試用本機對端；上述案例尚不代表已有對應測試。

## 實作前待決事項

Soft／Hard 各自的停止 reason、回覆送不出時是否執行、保存失敗時能否接受重啟、reset 完成條件。

參考：[功能盤點與來源](README.md)、[PRD](../PRD.md) §3、[OCPP 規則](../OCPP_RULES.md)。完整 wire 欄位與 Profile 行為仍須以 [OCA OCPP 1.6 套件及勘誤](https://openchargealliance.org/download-ocpp/) 核對。
