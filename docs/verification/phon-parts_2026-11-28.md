# 具名音形部分驗證（2026-11-28）

契約：[具名音形部分](../implementation/phon-parts.md)；
操作：[英語、德語與漢語](../../tutorials/phon-parts/README.md)。
環境：Windows／PowerShell、Asia/Taipei；`rustc 1.97.1 (8bab26f4f 2026-07-14)`、
`cargo 1.97.1 (c980f4866 2026-06-30)`。離線使用既有依賴快取。

## 引擎範圍與契約

本次是確定性的共時構式擴充：來源仍是不可變的 Language／Sign 快照，
每次套用建立自己的 occurrence。`PhonPart` 是該 occurrence 的具名材料，
不新增語義 Sign，也不把音形重複解讀成多個 predicate。

來源語法經 parser、名義介面驗證、slot 綁定、context 傳遞、順序 case 選擇、
材料求值與位置檢查，最後進入既有音韻流程。相同 occurrence 的重複部分引用
共用選定結果；不同 occurrence 的 context 和選形互不污染。重新約束 derived filler
會從未選形的來源重建。待定 context 的直接或間接循環報錯，不以 base 猜測結果。

材料保留 SignId、定義 NodeId、被覆寫來源、occurrence 路徑及 UTF-8 byte 區間。
整體改寫後若無內部區間映射，父層只保留整體材料區間，子層仍保留改寫前 trace。
source／sidecar、`.chg` 四原語和 GraphStore 沿用同一個來源模型。
未更動歷時時間軸、隨機抽樣、人口／擴散模型或 construction network 的更新規則。

## 需求、實作與證據

以下是本專案新增能力；原有整體引用、音變、順序 case 及來源編輯語意繼續保留。

| 行為 | 實作入口 | 可觀測斷言與反例 |
|---|---|---|
| `phon: parts:`、`{$slot.verb[head]}`、`{$self[head]}` | [parser](../../crates/language/src/parser.rs)、[reference](../../crates/language/src/reference.rs)、[printer](../../crates/language/src/printer.rs) | parse／print／reparse；前向部分依賴；不同 block 的同名定義仍有不同來源節點；數字、動態、切片與鏈式索引拒絕 |
| 型別公開固定部分介面 | [validation/parts](../../crates/language/src/system/validation/parts.rs)、[ontology](../../crates/language/src/ontology.rs) | trait 預設與覆寫、具體 Sign 型別、泛型上界及巢狀成員；未知部分、無介面 wildcard、分支新增名稱與未定義部分拒絕 |
| 完整 occurrence 才能供應材料 | [construction](../../crates/language/src/construction.rs)、[system](../../crates/language/src/system.rs)、[schedule](../../crates/language/src/phon_parts/schedule.rs) | required slot／role／part 均驗證；先傳 context 再選形；兩個 occurrence 使用不同形式；derived filler 重新約束；間接循環失敗而同名字面值成功 |
| 發音次數與語義節點分開 | [phon_parts](../../crates/language/src/phon_parts.rs) | 漢語 AAB 有兩個 head 材料區間而仍只有一個 predicate；未用部分不自動附加；整體加部分須明寫；巢狀再公開保留來源鏈 |
| 零材料與未定義整體不同 | [phon_parts](../../crates/language/src/phon_parts.rs) | `//` 可產生空材料；parts-only 可被部分查詢；要求未定義整體得到 `PHON_WHOLE_UNDEFINED`，不隱含串接 |
| 位置取決於選中的實際材料 | [system/phon](../../crates/language/src/system/phon.rs)、[phon_parts](../../crates/language/src/phon_parts.rs) | `before` 方向、`adjacent`、插入發音材料、空白／`+`、重複位置、缺席／空部分；realization 切換模板後重算區間 |
| 子詞形與全語音變的順序 | [system/phon](../../crates/language/src/system/phon.rs) | 子詞局部 realization 先完成；組合後全語音變只執行一次，斷言 `cb → ba`；parts owner 的整體局部規則／realization 被拒絕 |
| 已選定 Sign 值供外部讀取 | [system/phon](../../crates/language/src/system/phon.rs)、[system/values](../../crates/language/src/system/values.rs) | `realize_sign_part`、token 部分查詢、泛型與 Paradigm；不重選外層 Paradigm、不要求存在整體模板；來源保持不變 |
| 身分、改名與四原語 | [identity/part_refs](../../crates/language/src/identity/part_refs.rs)、[changeset/edit](../../crates/changeset/src/edit.rs) | 介面／實作／引用共同改名，無關同名部分保持；巢狀、捕捉上界與匯出別名可追溯；碰撞原子失敗；新增／移動／刪除／更新後重播相同 source／sidecar |
| 套件與保存 | [language 測試](../../crates/language/tests/phon_parts.rs)、[store_roundtrip](../../crates/persistence/tests/store_roundtrip.rs) | package NodeId namespace 正確且來源變更反映到輸出；GraphStore 重開後 source／sidecar、完整 token、case trace 和材料來源相同 |
| 真實 CLI | [CLI 測試](../../crates/cli/tests/phon_parts.rs)、[三語 fixture](../../tutorials/phon-parts/phrases.lang) | 英語合併／分離與弱代詞限制、德語 V1／V2／句末、漢語 AAB；trace 帶來源身分；不合法分離回非零退出且沒有 surface |

主要測試：

- [language／phon_parts.rs](../../crates/language/tests/phon_parts.rs)：20 個測試函式，含多組正例、反例、邊界與順序組合。
- [changeset／phon_parts.rs](../../crates/changeset/tests/phon_parts.rs)：9 個測試函式。
- [CLI／phon_parts.rs](../../crates/cli/tests/phon_parts.rs)：4 個測試函式。
- [persistence／store_roundtrip.rs](../../crates/persistence/tests/store_roundtrip.rs)：新增 1 個部分材料保存案例；該檔共 20 個測試。

這 34 個功能案例以表層、語義、身分、trace 及 round trip／replay 交叉驗證，
並保留舊語法的英語與德語／漢語教程作為回歸基準；不是自然語言 corpus 的完整覆蓋率。

## 執行結果

最後兩項修正的針對性驗證：

```sh
cargo test -p conlang-language --test phon_parts --locked --offline
cargo test -p conlang-changeset --test phon_parts --locked --offline
```

分別 **20 passed** 與 **9 passed**，皆退出碼 0、0 failed、0 ignored。
日誌：`target/phon-parts-final-dependencies.log`、`target/phon-parts-alias-final.log`。
其中循環判定改為讀取結構化欄位存取，不把 enum 字面值誤判成依賴；
匯出別名改名沿用既有來源別名解析，不建立新的來源身分。

最終 workspace 命令：

```sh
cargo test --workspace --locked --offline
```

退出碼 0；167 份測試摘要合計 **1,491 passed、0 failed、1 ignored、0 measured、0 filtered**。
唯一 ignored 是既有 `crates/app/src/ipc.rs` 第 13 行的文件範例。
此輪包含桌面 Rust crate，沒有排除 workspace 成員；既有 case、泛型、套件、
identity 相容、changeset、app、CLI 與持久化回歸都在同一輪通過。
這不等於桌面前端或 GUI 已完成驗收。

執行紀錄：`target/phon-parts-workspace-20261128.log`；
機器可讀摘要：`target/phon-parts-test-summary-20261128.json`。
編譯期間有 Windows incremental cache 無法 hard-link 而改用複製的警告，
未阻止編譯或測試；未為了消除既有警告修改其他功能。

本功能的 7 個新增 Rust 模組／測試檔通過 `rustfmt --check --edition 2021`，
工作樹通過 `git diff --check`。實作契約、驗證紀錄、三語操作與原始提案中的
45 個本地文件連結目標皆存在，檢查結果存於 `target/phon-parts-source-checks-20261128.json`。
既有檔案只整理本次改動範圍，未宣稱全倉庫通過格式檢查。

## 相容性、限制與未驗範圍

有 parts 的 sidecar 使用 `reference_semantics = 6`，舊版本收集器保留；
編譯快取語意版本為 `conlang-compile/12`。來源以 `LanguageDocument` 保存時具有持續 NodeId，
直接 parse 產生的來源編號則是暫態編號。

v1 明確不支援 parts owner 的整體局部 phon 規則／realization、動態部分索引、
任意公式的不動點求解或自動的自然語言粒子移位。英語、德語與漢語範例的語序限制
由型別、特徵、case 與構式指定；Symbol 表只用於正字法診斷。
API 讀出的部分是音變前材料，不是個別執行全語音變後的最終 surface。

未執行桌面前端、GUI E2E、獨立 Tshiatūn workspace 或 WASM target 檢查。
工作樹在開始前已有其他變更；本功能以 `target/phon-parts-baseline-20261125/` 對照執行前內容，
沒有重設、清除、提交或發布其他工作。`target/` 日誌與快照為本機驗證證據，不是發行資產。
