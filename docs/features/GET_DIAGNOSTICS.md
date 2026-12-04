# GetDiagnostics 功能規格與驗收

## 範圍與目前狀態

Profile：Firmware Management。CALL 方向：CS → CP。專案範圍：相容性補充。本文件是實作與驗收依據草案，不代表 runtime 已完成；相容性補充項目須先確認啟用範圍。

未實作。Request 必填 location；可選 retries、retryInterval、startTime、stopTime。Response 可選 fileName；空物件也可表示沒有可提供檔案。

## 流程與責任

接受診斷要求後，由獨立 IO 工作建立與上傳診斷檔，每樁 owner 追蹤工作狀態並產生 DiagnosticsStatusNotification。命令回覆不代表上傳成功。模擬上傳與真實檔案上傳需先選定，不能只回 fileName 就宣稱完成。

共同的連線世代、ID 配對、30 秒 CALL timeout、註冊 gate、錯誤與取消要求見 [共同協定](OCPP_PROTOCOL.md)。狀態由每樁 owner 提交，IO 與 codec 不修改 domain。尚未定義的分支不得自行填入產品預設值。

## 訊息範例

以下是測試資料與一組回覆範例，不表示所有情況均成功或設定已核准。欄位摘要不取代完整 schema。

```json
[
  2,
  "example-001",
  "GetDiagnostics",
  {
    "location": "https://diagnostics.example.invalid/upload"
  }
]
```

```json
[
  3,
  "example-001",
  {
    "fileName": "SIM-diagnostics.log"
  }
]
```

## 目標驗收案例

| 編號 | 案例與預期結果 |
| --- | --- |
| GD-01 | 有診斷檔時回 fileName 並追蹤上傳，無檔案時回空物件。 |
| GD-02 | 時間範圍、上傳失敗、取消與重試均可觀察，不阻塞 Heartbeat 或交易。 |

另須涵蓋 request／response 的必填、型別、枚舉、邊界值與非法 payload。時間測試用可控時鐘，網路測試用本機對端；上述案例尚不代表已有對應測試。

## 實作前待決事項

傳輸協定、診斷內容與遮罩、上傳模擬方式、重試預設與保存期限。

參考：[功能盤點與來源](README.md)、[PRD](../PRD.md) §3、[OCPP 規則](../OCPP_RULES.md)。完整 wire 欄位與 Profile 行為仍須以 [OCA OCPP 1.6 套件及勘誤](https://openchargealliance.org/download-ocpp/) 核對。
