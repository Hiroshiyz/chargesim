# ReserveNow 功能規格與驗收

## 範圍與目前狀態

Profile：Reservation。CALL 方向：CS → CP。專案範圍：相容性補充。本文件是實作與驗收依據草案，不代表 runtime 已完成；相容性補充項目須先確認啟用範圍。

未實作。Request 必填 connectorId、expiryDate、idTag、reservationId；可選 parentIdTag。Response status 為 Accepted／Faulted／Occupied／Rejected／Unavailable。

## 流程與責任

由每樁 owner 管理預約、有效期限與 token 的可用槍口範圍。過期、取消與符合條件的開始交易應各只消耗一次預約；需要時 StartTransaction 帶 reservationId。connectorId=0 的預約能力受 ReserveConnectorZeroSupported 控制，不能預設為任意選槍。

共同的連線世代、ID 配對、30 秒 CALL timeout、註冊 gate、錯誤與取消要求見 [共同協定](OCPP_PROTOCOL.md)。狀態由每樁 owner 提交，IO 與 codec 不修改 domain。尚未定義的分支不得自行填入產品預設值。

## 訊息範例

以下是測試資料與一組回覆範例，不表示所有情況均成功或設定已核准。欄位摘要不取代完整 schema。

```json
[
  2,
  "example-001",
  "ReserveNow",
  {
    "connectorId": 1,
    "expiryDate": "2026-12-04T02:00:00Z",
    "idTag": "SIM0000000001",
    "reservationId": 201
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
| RN-01 | 可預約槍接受後阻擋不符合 token 的交易，符合條件的開始帶正確 reservationId。 |
| RN-02 | 佔用、故障、不可用與過期請求分別處理；可控時間到期後釋放一次。 |

另須涵蓋 request／response 的必填、型別、枚舉、邊界值與非法 payload。時間測試用可控時鐘，網路測試用本機對端；上述案例尚不代表已有對應測試。

## 實作前待決事項

是否啟用預約、parentIdTag 配對、整樁預約選槍、替換及持久化策略。

參考：[功能盤點與來源](README.md)、[PRD](../PRD.md) §3、[OCPP 規則](../OCPP_RULES.md)。完整 wire 欄位與 Profile 行為仍須以 [OCA OCPP 1.6 套件及勘誤](https://openchargealliance.org/download-ocpp/) 核對。
