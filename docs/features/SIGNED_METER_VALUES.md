# Eichrecht／OCMF 簽章電表值

## 狀態與範圍

未實作／PRD M3.5 必要。尚無 OCMF 型別、密碼學 dependency、私鑰保存或匯出入口。這是 MeterValues／StopTransaction 的樣本格式擴充，不增加另一個基礎 OCPP action，也不代表已取得法規符合性認證。

## PRD 已確定的契約

- 每樁一組 ECDSA secp256r1 金鑰，私鑰保存至 state_file，重啟沿用。
- 交易開始與結束產生 OCMF 資料；PRD 示意外層為 `OCMF|{資料 JSON}|{"SD":"<簽章 hex>","SA":"ECDSA-secp256r1-SHA256"}`。這是 PRD 的格式方向，仍須與對端及選定 OCMF 版本核對，不能直接當成已驗證的完整 OCMF 契約。
- 使用 sampledValue 的 `format=SignedData`，`context=Transaction.Begin`／`Transaction.End`。放入 MeterValues，以及 StopTransaction.transactionData 內相應的 MeterValue 結構；OCMF 封裝放在 value 字串。
- `chargesim keys export` 匯出公鑰清單；可選擇注入錯誤簽章測試 CSMS 驗章。

## 流程與一致性

每樁 owner 固定交易與電表快照後，交給簽章模組產生封裝。簽章模組不改變 meterStart／meterStop、交易狀態或 domain 時間。待送出的已簽資料跟交易結束快照一起保存；重送不得使用另一個讀數重新簽一份不同結果。

需要確認實際簽署的 bytes、JSON 編碼與欄位、簽章表示、電表及交易識別、公鑰格式，以及對端認可的演算法標記。JSON 顯示相同但 byte sequence 不同可能導致驗章失敗，不能自行選序列化順序後宣稱相容。

錯誤簽章模式只破壞測試樣本的簽章，不改變保存的私鑰或正常樣本；事件紀錄明確標示故障注入。一般 OCPP 日誌不得印出私鑰。

## 目標驗收

| 編號 | 案例與預期結果 |
| --- | --- |
| SM-01 | 以固定金鑰與開始／結束快照，獨立 verifier 及既有 CSMS 均能驗章，Wh 與交易資料一致。 |
| SM-02 | MeterValues 與 StopTransaction 的 transactionData 保持正確嵌套，value 為字串，context／format 正確。 |
| SM-03 | 改動資料或啟用錯誤簽章後 verifier 判定失敗，正常路徑仍可驗證。 |
| SM-04 | 重啟沿用同一公鑰，重送沿用已固定的簽章封裝；匯出只包含公鑰與必要識別。 |
| SM-05 | 簽章或金鑰保存失敗有可觀察結果，不把缺失簽章當成成功的 SignedData。 |

## 實作前待決事項

PRD 已列公鑰登錄在 CSMS、eMSP 或兩邊為待確認事項；另需決定 OCMF 版本與完整欄位、簽署 byte 契約、對端演算法標記、簽章編碼、公鑰匯出格式、crypto crate、失敗時是否阻擋交易。應以測試向量與現有 CSMS 驗章器先確認相容性，不能只靠同一套簽署與驗證程式互驗。

參考：[PRD](../PRD.md) §3.5、§7、[MeterValues](METER_VALUES.md)、[StopTransaction](STOP_TRANSACTION.md)、[持久化與恢復](TRANSACTION_RECOVERY.md)。
