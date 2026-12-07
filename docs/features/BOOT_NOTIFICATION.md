# BootNotification 功能規格與驗收

## 目前實作狀態

模型與流程已實作（`src/charger/session.rs`）；Core，CP → CS，PRD 必要。`src/ocpp/boot_notification.rs` 已有 request／response、三種 RegistrationStatus、欄位長度與 Timestamp 驗證及 unit tests；`tests/ocpp_protocol.rs` 有訊框與解析整合測試。BN-01～BN-10 的測試在 `session_tests.rs`、`config.rs` 與 `tests/charger_online.rs`；BN-09 的真正重啟（Reset）屬 M4，尚未測試。

模型使用 `i64` 儲存 interval，允許負整數通過 schema 層；執行排程前須驗證範圍。optional 欄位缺席可接受，明確 null、未知欄位與非物件 payload 會被拒絕。索引與共用契約見 [README](README.md)、[OCPP_PROTOCOL](OCPP_PROTOCOL.md)。

## 目標與範圍

充電樁啟動或重啟後向 Central System 註冊，由每樁狀態 Task 更新註冊結果並控制後續 OCPP 訊息。此規格涵蓋註冊、回覆配對、重試時序及傳輸故障。若專案已有 Heartbeat、StatusNotification 或 Central System 入站 handler，沿用其入口。新增這些功能、調整充電演算法或定義離線交易政策需要另行規格。

## 訊息契約

- `BootNotification.req` 必填 `chargePointVendor` 與 `chargePointModel`，上限各 20 字元，值取自該樁已核准的設定。可選欄位依既有設定與 OCA JSON schema 送出。範例只含必填欄位。
- `BootNotification.conf` 必填 `status`、`currentTime` 和 `interval`。`status` 只能是 `Accepted`、`Pending`、`Rejected`。`currentTime` 是協定 date-time；`interval` 是整數秒，處理時須檢查負值及計時範圍，避免溢位。採用 OCA JSON schema 與適用勘誤核對欄位。
- 每次發送分配該連線未用過的 CALL ID。每樁 Task 只接受目前有效的 BootNotification 嘗試所對應的連線與 ID。舊、重複或不相干回覆不得改變註冊狀態。
- 以下訊息 ID、廠牌、型號與時間僅供測試。

```json
[2, "boot-1", "BootNotification", {"chargePointVendor":"TestVendor","chargePointModel":"TestModel"}]
```

```json
[3, "boot-1", {"status":"Accepted","currentTime":"2026-12-04T00:00:00Z","interval":60}]
```

## 流程與狀態轉移

| 條件 | 每樁狀態 Task 的可觀察行為 |
| --- | --- |
| 啟動或重啟，且本次連線已可用 | 送出一筆 BootNotification。等待有效回覆期間，阻擋其他樁端主動請求，包含先前排隊的請求。 |
| 收到配對的 `Accepted` | 轉為已註冊，結束本次待回覆並撤銷註冊重試。將 `interval` 交給既有 Heartbeat 流程，並將 `currentTime` 提供給協定時鐘同步流程。依既有規則開放後續 OCPP 請求。 |
| 收到配對的 `Pending` | 保持待核准，維持可用的連線，將 `interval` 用作例行 BootNotification 重試的最短等待。維持既有且合乎協定的入站處理，限制其他樁端主動請求。 |
| 收到配對的 `Rejected` | 進入拒絕狀態，依 `interval` 等待。等待期間禁止全部 OCPP 出站訊息。拒絕狀態下忽略 Central System 主動發出的請求。 |
| 重試到期 | 若狀態及計時事件仍有效、連線可用且沒有有效的 BootNotification 嘗試，送出一筆新 CALL。若連線不可用，交由已核准的恢復策略處理。 |
| 同一請求收到 `CALLERROR`、逾時、斷線或寫入失敗 | 結束失效的待回覆紀錄，留下可觀察的失敗原因，維持註冊限制並交給既有恢復流程。 |
| 收到格式不合法的回覆 | 記錄協定錯誤。維持註冊限制，沿用既有協定錯誤與逾時處理。 |

狀態名稱可對應既有型別。計算等待期限用可控的單調時鐘。連線變更、逾時、重啟和重複計時事件在同一擁有者內處理，送出指令前再次確認其有效性。

## 實作前確認的專案選項

已決定：重試等待、重連與 `interval = 0` 的規則見 [PRD](../PRD.md) §3.1、§3.2。以下保留原始問題作為背景。

查找已核准的設定或決策。找不到依據時，請維護者決定受影響的行為，並先實作有明確依據的部分。

- `Pending` 或 `Rejected` 收到 `interval = 0` 時採用的防洪泛等待值或算法。
- PRD 已指定 CALL 逾時 30 秒，斷線採 1、2、4… 秒、上限 60 秒加 jitter 的重連退避。尚需決定 Boot CALL 失敗的恢復策略與重試上限；不可把連線退避當成 Pending／Rejected 的 interval。
- 未重啟時的重連策略，包括已註冊、仍待核准和仍處於拒絕等待的情形。
- `Accepted` 後與 Heartbeat 和協定時鐘的既有整合點，包含 `interval = 0` 的 Heartbeat 行為。

## 驗收案例

在正常啟動入口搭配本機可控 WebSocket 對端驗證訊框及事件。時序測試用可控時鐘。正數、等待秒數及逾時數值在測試中可透過 fixture 明確注入。

| 編號 | 給定與動作 | 預期結果 |
| --- | --- | --- |
| BN-01 | 以有效樁設定首次啟動，完成握手並送入一筆既有排隊業務請求。 | 一筆 `BootNotification` CALL 先送出，欄位與設定一致。取得註冊結果前無其他樁端主動請求。 |
| BN-02 | 回傳相同 ID 的合法 `Accepted`，`interval = 60`。 | 進入已註冊，Heartbeat 整合邊界收到 60 秒，協定時鐘整合邊界收到 `currentTime`，本次嘗試只完成一次。 |
| BN-03 | 回傳 `Pending`，`interval = 20`，在期限前以專案已支援的查詢測試入站處理。 | 未開放一般樁端主動請求，既有且符合協定的查詢可獲回覆。20 秒前無例行重試，期限到達且仍符合發送條件時只送一筆新 CALL。 |
| BN-04 | 回傳 `Rejected`，`interval = 30`，等待中送入 Central System CALL，並模擬重連。 | 30 秒前無 OCPP 出站訊息，傳入的 CALL 未獲回覆。可用連線上期限到達後只送一筆註冊重試。 |
| BN-05 | 分別回傳 `Pending`、`Rejected`，`interval = 0`，並注入測試專用正數等待值。 | 走已核准策略的設定入口；期限前無立即重試或密集送出。 |
| BN-06 | 送入錯誤 ID、舊連線回覆、對已完成嘗試的重複回覆，以及缺欄位或狀態值不合法的回覆。 | 無額外註冊轉移或 Heartbeat 啟用，錯誤原因可從測試觀察到。 |
| BN-07 | 分別模擬配對 `CALLERROR`、逾時、斷線及寫入失敗，接著送入舊回覆。 | 失效的嘗試被清理，舊回覆無法解除註冊限制。恢復按核准策略或注入的測試策略執行。 |
| BN-08 | 兩樁同時註冊，可使用相同 CALL ID，一樁接受，另一樁待核准。 | 兩邊分別更新，通道、期限及是否放行後續請求互不影響。 |
| BN-09 | 在一樁已註冊後觸發真正重啟。另以僅斷線重連的事件驗證既有策略。 | 重啟使舊嘗試失效且重新註冊。只重連且已註冊、資料未變時，預期不因重連發新 CALL。有既有例外時依已核准分支驗證。 |
| BN-10 | 提供缺必填欄位或超過長度限制的樁設定。 | 可觀察到設定錯誤，沒有送出不合規的 BootNotification。 |

驗收時執行專案的 fmt、clippy 與 test 檢查。協定依據及例外見 [OCPP 規則](../OCPP_RULES.md)。

- [OCA OCPP 1.6 測試案例，Cold Boot Charge Point](https://openchargealliance.org/wp-content/uploads/2026/03/CompliancyTestTool-TestCaseDocument.pdf#page=9)
