# 未綁參數 base 與 Sign 值呼叫驗證（2026-11-22）

契約：[I37](../implementation/partial-base-and-value-calls.md)。
環境：Windows／PowerShell、Asia/Taipei；`rustc 1.97.1 (8bab26f4f 2026-07-14)`、
`cargo 1.97.1 (c980f4866 2026-06-30)`。離線使用既有依賴快取。

## 引擎範圍

本次修改確定性的共時 Sign／Paradigm 求值：使用目前語言快照、typed case、部分套用值與剩餘參數，
經 token 規則、Sign 選擇、phon projection、realization 與音變得到結果。
來源 NodeId、實際 SignId、token 語意和表層分別驗證，不以字串相同代替身分或語意一致。
來源 graph 與 `.chg` 的保存／重播沿用既有持久化層，沒有新增可持久化的 runtime partial token 種類。
未修改歷時事件順序、隨機抽樣、人口／擴散模型或 construction network 更新規則。

## 行為與證據

| 契約 | 可觀測證據 |
|---|---|
| 必要參數未綁時進入本層 base | required slot 的值讀取與分類條件進入 base；跳過較後普通分支；較早已命中分支仍優先；trace 帶 `CASE_UNBOUND_PARAMETER` |
| 真正錯誤不回退 | 已提供 filler 缺少必要 feature、未知 slot、錯型、重複／已綁參數及未綁 callee 均報錯；optional 缺席仍按 Unmatched 處理 |
| Paradigm 先選成員，續用只重算選中 Sign | 直接與鏈式套用比對結果；改變後續 caller bundle 不重選外層 Paradigm；保存的 partial 原值保持不變 |
| 續用重建來源狀態 | 多次填入保留原有引數及 roles，重新執行來源規則；自由參數別名與來源 slot map 可組合；`$self` 與槽內 Sign 值走相同續用機制 |
| 身分與完整推導 | 明確回傳 Stored Sign 後，`derive`、phon projection 與 `realize_sign_value` 使用實際選中 SignId；斷言語意及表層；partial 完整 phon 仍拒絕未飽和值 |
| 模板與作用域 | 直接 Sign 與 trait 模板的部分套用行為等價；巢狀泛型捕捉有效；鏈式 callee 與引數中的套件 private 引用被拒絕 |
| 語法與來源身分 | print／reparse 保留新呼叫；巢狀 callee 有獨立 Application NodeId；舊具名引用與指紋相容；新語法 sidecar 不接受偽裝為 reference semantics 4 |
| 修改與重播 | callee 更新、槽引用及 autofill 改名、來源差異重建與 replay；Factory 的入參與回傳 Sign 的入參分開改名；重播後再次實際求值 |
| 保存與公開入口 | GraphStore 重開比對來源、sidecar、部分值與完整結果；真實 CLI 預覽顯示 partial、診斷碼與剩餘參數，錯誤退出為非零 |
| 過去式範例 | 真實 CLI 完整推導 [past.lang](../../tutorials/partial-value-calls/past.lang)：一般詞形 `walked`、Paradigm suppletion `went`、phon 分支 ablaut `sang` |

主要測試：

- [language／partial_base_value_calls.rs](../../crates/language/tests/partial_base_value_calls.rs)：14 個行為案例。
- [language／authoring_contract_audit.rs](../../crates/language/tests/authoring_contract_audit.rs)：包含 Stored Sign projection 的完整表層驗證。
- [changeset／value_calls.rs](../../crates/changeset/tests/value_calls.rs)：6 個來源身分、改名及 replay 案例。
- [CLI／preview.rs](../../crates/cli/tests/preview.rs)：新增 partial inspect、錯誤反例及三種過去式表層驗收。
- [persistence／store_roundtrip.rs](../../crates/persistence/tests/store_roundtrip.rs)：新增 I37 語法與求值的保存／重開案例。

## 執行結果

針對最後修改的測試：

```sh
cargo test -p conlang-language --test partial_base_value_calls --test authoring_contract_audit --test fp_v2 -p conlang-changeset --test value_calls --locked --offline --message-format=short
```

退出碼 0；4 份摘要合計 **54 passed、0 failed、0 ignored**。
紀錄：`target/partial-base-value-calls/final-focused-tests.log`。

最終工作區命令：

```sh
cargo test --workspace --locked --offline --no-fail-fast --message-format=short
```

退出碼 0；164 份摘要合計 **1,457 passed、0 failed、1 ignored、0 measured、0 filtered**。
紀錄：`target/partial-base-value-calls/final-workspace-tests.log`；計數摘要：`final-test-summary.json`，位於同一目錄。
唯一 ignored 是既有 `crates/app/src/ipc.rs` 的文件範例。此命令包含桌面 Rust crate，未排除 workspace 成員。

既有 case 統一、FP、Paradigm、模板、巢狀型別、實例型別、具名型別實參、套件可見性、
舊 identity 相容與 changeset／app／CLI 測試都包含在同一輪。開發中曾由回歸測試指出
「Stored Sign projection 必須失敗」的舊限制斷言；本次能力已解除該限制，更新為實際表層斷言後，
由上述最終完整回歸再驗證。

本次新增及主要重寫的 5 個 Rust 檔案通過 `rustfmt --check`；相關既有 Rust 檔案的
`git diff --check` 通過。相對執行前備份的新增行沒有尾端空白，26 個新增本地文件連結的目標均存在。
檢查清單存於 `target/partial-base-value-calls/final-source-checks.json`。

## 相容性與限制

使用新語法的文件採 `reference_semantics = 5`；舊具名呼叫保留原有引用與結構指紋。
編譯快取語意版本為 `conlang-compile/11`。未因新增 call target 而改變 Paradigm 成員的具名 Sign 限制。

此次 Rust workspace 包含桌面 Rust crate；沒有執行前端、GUI E2E、獨立 Tshiatūn workspace 或 WASM target 檢查。
教學的字母符號用來驗證組合，不代表完整標準英語音系或 TP 分析。
partial filler 的剩餘參數仍依既有規則傳到外層；呼叫回傳新值，不會就地填滿 TP 中原有的 head filler。
一般 feature 規則不會自動延後，也沒有新增全域依賴排程。

工作樹原已有大量未提交變更；本次以 `target/partial-base-value-calls/baseline/` 對照執行前內容，
未重設、清除或提交其他工作。
