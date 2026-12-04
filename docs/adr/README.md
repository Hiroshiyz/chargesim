# Architecture Decision Records

記錄已核准的架構決策。每份 ADR 一個決策，編號遞增不重用；決策改變時新增一份 ADR 並把舊的標為 Superseded，不直接改寫舊結論。

| 編號 | 標題 | 狀態 |
| --- | --- | --- |
| [0001](0001-charger-state-task-and-io-task.md) | 每樁狀態 Task 與 IO Task 分離 | Accepted |
| [0002](0002-station-scope-and-charger-independence.md) | 一個 process 一個場站，樁彼此獨立 | Accepted |

## 範本

```markdown
# NNNN. 標題

- 狀態：Proposed | Accepted | Superseded by NNNN
- 日期：YYYY-MM-DD

## 背景
## 決策
## 後果
## 考慮過的替代方案
```
