# UpdateFirmware 功能規格與驗收

## 範圍與目前狀態

Profile：Firmware Management。CALL 方向：CS → CP。專案範圍：相容性補充。本文件是實作與驗收依據草案，不代表 runtime 已完成；相容性補充項目須先確認啟用範圍。

未實作。Request 必填 location、retrieveDate；可選 retries、retryInterval。Response 為 `{}`。

## 流程與責任

排程下載與安裝模擬，進度由 FirmwareStatusNotification 回報。空回覆只是命令回覆，不能代表安裝完成。此專案是模擬器；除非另有明確授權，規格不包含替換本機 executable 或執行下載內容。交易與安裝／重啟衝突需先定義。

共同的連線世代、ID 配對、30 秒 CALL timeout、註冊 gate、錯誤與取消要求見 [共同協定](OCPP_PROTOCOL.md)。狀態由每樁 owner 提交，IO 與 codec 不修改 domain。尚未定義的分支不得自行填入產品預設值。

## 訊息範例

以下是測試資料與一組回覆範例，不表示所有情況均成功或設定已核准。欄位摘要不取代完整 schema。

```json
[
  2,
  "example-001",
  "UpdateFirmware",
  {
    "location": "https://firmware.example.invalid/sim.bin",
    "retrieveDate": "2026-12-04T01:00:00Z"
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
| UF-01 | 可控時鐘到 retrieveDate 後啟動核准的模擬工作，下載與安裝分階段觀察。 |
| UF-02 | 過期日期、下載失敗、安裝失敗與交易衝突依政策處理，不影響其他樁。 |

另須涵蓋 request／response 的必填、型別、枚舉、邊界值與非法 payload。時間測試用可控時鐘，網路測試用本機對端；上述案例尚不代表已有對應測試。

## 實作前待決事項

模擬韌體版本、工作覆蓋規則、安裝時點、重試預設、成功後是否觸發真正的邏輯重啟。

參考：[功能盤點與來源](README.md)、[PRD](../PRD.md) §3、[OCPP 規則](../OCPP_RULES.md)。完整 wire 欄位與 Profile 行為仍須以 [OCA OCPP 1.6 套件及勘誤](https://openchargealliance.org/download-ocpp/) 核對。
