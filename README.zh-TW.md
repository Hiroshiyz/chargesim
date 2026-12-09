# chargesim — OCPP 1.6J 充電樁模擬器

[English](README.md) | **繁體中文**

用 Rust 實作的充電樁模擬器，扮演充電樁韌體的通訊層：產生多支虛擬充電樁，模擬車輛插槍、授權、充電與拔槍，並透過 OCPP 1.6J（JSON over WebSocket）連線到 Central System（CSMS）。

```text
chargesim（一個 process = 多個 Site） ──OCPP 1.6J / WebSocket──▶ CSMS
```

> **狀態：開發初期。** 樁已經可以連線、註冊、送 Heartbeat 與回報槍口狀態，並能從網頁控制台操作。充電交易尚未實作，見[里程碑](#里程碑)。

## 目標

- 單一服務管理多個 Site，全服務最多 50 支彼此獨立的樁；場站只作分組，不執行跨樁電力調度。
- 三種啟動方式：AutoCharge（`VID:` + 車輛 MAC）、RFID、App（`RemoteStartTransaction`）。
- 電表讀數與未結束交易寫入檔案，重啟後接續累計，不歸零。
- Eichrecht 簽章電表值（OCMF，ECDSA secp256r1）。
- 透過網頁控制台、終端機介面（Ratatui）與本機 REST API 操作模擬。
- 結果可重現：固定 seed 會產生相同的 ID 與行為。

## 目前進度

| 元件 | 狀態 |
| --- | --- |
| OCPP-J 訊框：CALL／CALLRESULT／CALLERROR 解析與序列化 | 已實作、有測試 |
| 訊息模型：BootNotification、Heartbeat、StatusNotification、Authorize | 已實作、有測試 |
| `ws://` 連線、註冊、Heartbeat、狀態通知、重連 | 已實作、有測試 |
| TOML 設定（可混搭 AC／DC）、`run` 指令 | 已實作、有測試 |
| REST API 與網頁控制台：新增／移除樁、插拔槍、故障、斷線、OCPP 訊息 | 已實作 |
| 多場站 CRUD、指定站建樁、批次啟停／連線、停止後編輯設備 | 已實作、有測試 |
| `wss://`、Basic Auth | 尚未實作 |
| 授權、交易、MeterValues、遠端指令 | 尚未實作 |
| 終端機介面（TUI） | 尚未實作 |

OCPP 1.6 全部 28 個 action 的狀態見 [docs/features/README.md](docs/features/README.md)。

## 開始使用

需求：Rust stable（edition 2024）。

```bash
git clone https://github.com/Hiroshiyz/chargesim.git
cd chargesim
cargo run --example fake_csms                          # 終端機 1：本機假 CSMS
cargo run -- run --config simulator.example.toml         # 終端機 2：模擬器
```

用瀏覽器開啟 <http://127.0.0.1:8090> 就能看到網頁控制台。新多站範例使用 `simulator.example.toml`，舊 `station.example.toml` 仍可使用。要連自己的 CSMS，複製設定檔 並修改 `csms_url`。按 Ctrl+C 結束。

Runtime 停止會保留設備設定；重新啟動視為開機並重新 Boot。動態新增／修改／刪除只在執行期間有效，不寫回 TOML。場站功率尚未量測時顯示「尚未提供」。

取得特定版本（目前尚未發布任何版本；預計 M1 完成時發布 `v0.1.0`）：

```bash
git clone --branch v0.1.0 https://github.com/Hiroshiyz/chargesim.git
```

## 里程碑

| 階段 | 內容 | 驗收 |
| --- | --- | --- |
| M1 | 單樁上線：Boot → Heartbeat → StatusNotification | 現有 CSMS 看到樁上線 |
| M2 | 單樁完整充電 | 交易度數正確 |
| M3 | TOML 設定、多樁、卡號池、三種啟動方式 | 10～50 支樁同時運作，互不影響 |
| M3.5 | Eichrecht 簽章電表值 | CSMS 能驗章 |
| M4 | CLI、Ratatui TUI、控制 API、回應遠端指令 | 可從 TUI 與 API 操作 |

## 文件

| 文件 | 內容 |
| --- | --- |
| [PRD](docs/PRD.md) | 產品需求與待確認事項 |
| [架構](docs/ARCHITECTURE.md) | 分層、Task、Channel、時鐘、持久化 |
| [OCPP 規則](docs/OCPP_RULES.md) | 共用的 OCPP 1.6J 協定規則 |
| [程式規範](docs/CODING_STANDARDS.md) | Rust 撰寫規則 |
| [測試策略](docs/TESTING.md) | Unit、Protocol、Integration、Concurrency 測試 |
| [ADR](docs/adr/README.md) | 架構決策紀錄 |
| [功能規格](docs/features/README.md) | 逐 action 規格與驗收案例 |

## 參與開發

開 PR 前請先閱讀 [CONTRIBUTING.md](CONTRIBUTING.md)。簡單來說：從 `main` 開分支、commit 訊息採用 Conventional Commits，並確認 `cargo fmt`、`cargo clippy -- -D warnings` 與 `cargo test` 都通過。`main` 受保護，只有維護者能合併。

## 參考資料

- [Open Charge Alliance — OCPP 下載](https://openchargealliance.org/download-ocpp/)
