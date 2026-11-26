# Standard English grammar reconstruction

[返回 `.lang` 教學目錄](../README.md)

這組材料證明庫內的 Standard English 語法範疇可以經由持久 `.chg`
重建，而不只是在 Rust helper 內套用原語。

| 檔案 | 角色 |
|---|---|
| `base.lang` | 最小復原基底；**空檔**,canonical Language 為空(P28)。舊版有一行 `schema conlang.lang/v2`,那是 v1 淘汰後的 no-op,已移除 |
| `restore.chg` | 單一原子 statement，插入 17 個 Symbol、1 個 Class、37 個 trait 與 30 個 sign |
| `../../crates/language/lib/natural/en-standard/code/grammar.lang` | 目標 Standard English 快照 |

`restore.chg` 包含 base source、identity manifest 與四個 stdlib package lock
的 digest。任一基底或套件內容不符時，resolve 會在 replay 前拒絕。

## 這份材料的用途

這是歷時重建的參考快照，不是入門操作課。來源中的 digest 由引擎維護，手改會被 resolver 拒絕。讀者要修改自己的語言並觀察結果，請用[來源預覽](../引擎預覽與修改比較.md)；要學演化與保存，依[CLI 操作教學](../CLI操作教學_v1.md)進行。

維護者的重建與 round-trip 驗證見[開發驗證入口](../../docs/verification/README.md)。固定資料重生工具不屬於讀者的學習流程。
