# Sign 局部規則循環套用與 realization 模板禁止：驗證紀錄（2026-12-01）

契約：[realization 收縮 §2.1、§3 B4／D7](../implementation/realization收縮與規則分支_v0.1.md)。
環境：Windows 11，分支 `feat/tutorial-authoring` 未提交工作區；`tshiatun/` 子模組未變動。

## 測試

| 命令 | 結果 |
|---|---|
| `cargo test --workspace --locked` | 通過（含 `langcraft-desktop` 編譯） |
| `cargo test -p conlang-language` | 708 通過、0 失敗 |

新增 [`cyclic_local_phon.rs`](../../crates/language/tests/cyclic_local_phon.rs)：直接推導與
stored／derived filler 結果相同；局部規則先於 global 規則且只看該 Sign 產物；兩層巢狀由內而外；
模板 → 局部規則 → 分支規則；trait 繼承規則與 Sign 直寫規則等價。
[`realization_diagnostics.rs`](../../crates/language/tests/realization_diagnostics.rs) 新增 B4 正反例。

依新語意更新的既有測試（[`m1pp_system.rs`](../../crates/language/tests/m1pp_system.rs)）：

- `derived_token_can_fill_another_construction`：`Clause` 的 `o => u` 在填入 `Wrapper` 時不再丟失，
  期望由 `xdogrun` 改為 `xdugrun`。
- `public_surface_renders_structural_word_boundaries_as_spaces`：跨詞 `p => b / _ ## b @stage phrase`
  移到 `global trait`，使它仍在後循環 phrase 上執行、並保留詞括號斷言；表層 `ab ba` 不變。

未跑：`tshiatun` 子模組自己的測試（未改動）、WASM 建置、桌面 GUI。

## 外部語料迴歸

`cargo build --release -p conlang-cli` 後，以 `conlang preview <檔> --sign <ex_*>` 推導
`conlanggame/engine/game_t01.lang`～`game_t05.lang` 的全部 232 個 `sign ex_*`。
改動前後的 `表層:` 行逐列相同（232／232）。語料只讀，未修改。

## 示範：無條件 `%1` 規則直接寫在 `phon:`

在暫存複本加一個不公開 parts 的 `DimDirect`（`/{$slot.base}/` 加 `diminutive.qy` 的五條 `%1`
規則，不經 DimStem／autofill）。根節點 `DimDirect(base: dog())` 得 `pǐbpǐb`；作為填入值
`DemoClause(subject: DimDirect(base: dog()), …)` 時，`slot.subject` 亦為 `pǐbpǐb`。
直接改寫 `Diminutive` 會得到 `PHON_PART_RULE_SCOPE_UNDEFINED`（它繼承 `NounWord` 的 parts
介面）；放寬 parts 與整體規則互斥不在本次範圍。

## 行為邊界

- 局部規則不再出現在末端 `phon_steps`；它們和分支規則一樣是循環趟，結果只反映在實現輸入。
- B4 目前為 Warning，模板分支照舊求值；剩餘語料見契約 §3 D 表。

## 追加：決策登記與教學語料遷移（同日）

裁定登記為 I39（局部規則循環）與 I40（分支禁止模板）。D7 三處改為規則分支：
`encoding.lang` 的 `Give`、`past.lang` 的 `DefaultPast`、`tutorial_complete.lang`（及教學 §8／§9
對應區塊）的 `TutorialNP`。教學標記 `template-realization` 改名為 `rule-realization`。
既有斷言不變而通過：`paagibo`／`spaagibo`（`sem_prag_encoding`）、`walked`／`went`／`sang`
（CLI `preview`、`store_roundtrip`）、`dogs`／`dogs run`（`tutorial_examples`）。
遷移後 B4 只剩英文庫四個 Sign。
