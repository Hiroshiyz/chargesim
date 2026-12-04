# 貢獻指南

感謝參與 Charger Simulator 的開發。開始前請先讀 [PRD](docs/PRD.md)、[ARCHITECTURE](docs/ARCHITECTURE.md)、[CODING_STANDARDS](docs/CODING_STANDARDS.md) 與 [TESTING](docs/TESTING.md)。逐 action 的規格與驗收案例在 [docs/features/](docs/features/README.md)。

## 分支

```text
main                ← 永遠可編譯、CI 通過；只透過 PR 合併
 ├── feat/boot-notification
 ├── fix/parser-callerror
 └── docs/ocpp-rules
```

- `main` 是唯一的長期分支，不直接 commit 或 push 到 `main`。
- 每項工作從最新的 `main` 開一個短期分支，完成後開 PR 合回 `main`，合併後刪除分支。
- 分支名稱用前綴加簡短描述（小寫、以 `-` 連接）：

| 前綴 | 用途 |
| --- | --- |
| `feat/` | 新功能或新的 OCPP action |
| `fix/` | 修正 bug |
| `docs/` | 只改文件 |
| `refactor/` | 不改變行為的重構 |
| `test/` | 只新增或修改測試 |
| `chore/` | 建置、CI、依賴、設定 |

## Commit 訊息

採用 [Conventional Commits](https://www.conventionalcommits.org/)：

```text
<type>: <簡短描述>

<可選的詳細說明：為什麼要改、影響範圍>
```

- `type` 與分支前綴相同：`feat`、`fix`、`docs`、`refactor`、`test`、`chore`。
- 描述可用繁體中文或英文，說明「做了什麼」，細節放在內文。
- 一個 commit 只做一件事；不把無關的修改混在一起。

## Pull Request

開 PR 前：

1. 依 [TESTING](docs/TESTING.md#業務變更與測試同步)，業務邏輯的變更必須在同一個 PR 內更新測試與功能規格。
2. 在本機執行，全部通過（與 CI 相同）：

   ```bash
   cargo fmt --all -- --check
   cargo clippy --workspace --all-targets -- -D warnings
   cargo test --workspace
   ```

PR 說明需包含：

- 改了什麼、為什麼。
- 對應的功能規格與驗收案例編號（例如 `BN-03`）。
- 實際執行過的檢查與結果。
- 涉及 PRD、ADR 或業務規則變更時，列出需要維護者核准的決定。

### 合併規則

`main` 受 GitHub rulesets 保護，以下規則由 GitHub 強制執行：

- 不能直接 push 到 `main`，也不能 force push 或刪除 `main`；所有變更都必須透過 PR。
- CI（`Format, lint and test`）必須通過，且 PR 分支必須跟上最新的 `main`，才能合併。
- 只有維護者（repo admin）能合併 PR。其他協作者可以 push 自己的分支並開 PR，但不能合併。

審查方式：

- 其他人開的 PR：由維護者審查，同意後由維護者合併。
- 維護者自己開的 PR：GitHub 不允許作者 approve 自己的 PR，CI 通過即可合併。
- 多個 PR 有先後依賴時，依依賴順序合併；後合的 PR 先更新到最新的 `main`，等 CI 重跑通過再合併。

## 架構決策

改變 [ARCHITECTURE](docs/ARCHITECTURE.md) 的責任邊界、Task 模型或跨模組契約時，先在 [docs/adr/](docs/adr/README.md) 新增一份 ADR，核准後再實作。已核准的 ADR 不直接改寫；決策改變時新增一份並把舊的標為 Superseded。

## 版本與發布

版本號採 [SemVer](https://semver.org/lang/zh-TW/) `MAJOR.MINOR.PATCH`，只在 `main` 上打 tag：

| 遞增 | 時機 |
| --- | --- |
| MAJOR | 不相容變更：TOML 設定格式、CLI 參數、state_file 格式、REST API |
| MINOR | 新增功能：完成里程碑、支援新的 OCPP action |
| PATCH | 修正 bug，不改變介面 |

- `1.0.0` 以前（`0.x`）表示介面尚未穩定。里程碑對應：M1 = `v0.1.0`、M2 = `v0.2.0`…；M4 完成、介面穩定後發布 `v1.0.0`。
- 發布步驟：
  1. 開 PR 更新 `Cargo.toml` 的 `version`，合併到 `main`。
  2. 在該 commit 打 annotated tag，tag 名稱必須與 `Cargo.toml` 一致：

     ```bash
     git tag -a v0.1.0 -m "M1: 單樁上線"
     git push origin v0.1.0
     ```

  3. 在 GitHub 從該 tag 建立 Release，列出主要變更。
- 已推送的 tag 不移動、不刪除；發現問題時發布新的 PATCH 版本。
- 取得特定版本：

  ```bash
  git clone --branch v0.1.0 <repository-url>
  ```
