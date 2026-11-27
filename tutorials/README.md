# `.lang` 教學目錄

本目錄與 CLI 從同一 checkout 使用；新增操作入口目前在 feat/tutorial-authoring 工作分支，尚未發布。先建置本分支，不要混用另一個舊工作樹的執行檔。

第一次學習請按下列**分篇課程**順序，只維護自己的一份 `my-language.lang`。每篇聚焦一個新概念，說明要在現有檔案哪裡編輯、用現有引擎可看到什麼，以及看不到什麼。例詞是人造練習語言，`cat → cet`、`dog run` 不代表正確英語模型。

日常編輯先使用[來源預覽與修改比較](引擎預覽與修改比較.md)：不需建立專案，就能編譯自己的來源、填槽、提供 context、查看 trace 和比較兩版結果。完整旗標與限制只在該頁維護。

<a id="course"></a>
## 分篇課程：一個新概念一篇

從 [Symbol](lang-course/00-symbol.md) → [Class](lang-course/01-class.md) → [Sign](lang-course/02-sign.md) 開始；各篇的「上一篇／下一篇」會帶你往下走。用 `preview` 重讀修改後的同一份來源；若另做 `init`／詞典練習，每次使用新的專案目錄。

| 次序 | 只新增的概念 | 讀者目前能親自觀察 |
|---|---|---|
| 00 | [Symbol](lang-course/00-symbol.md) | --inventory 查看實際音段數 |
| 01 | [Class](lang-course/01-class.md) | --inventory 查看實際集合成員 |
| 02 | [Sign](lang-course/02-sign.md) | 完整推導，改音形與義項 |
| 03 | [trait 分類](lang-course/03-trait.md) | 改 belongs，觀察 syn.categories |
| 04 | [必填 slot](lang-course/04-slot.md) | `preview --slot` 比較合法填入、缺槽與類別錯誤 |
| 05 | [可省 slot](lang-course/05-optional-slot.md) | 比較省略 optional 與 required 槽 |
| 06 | [phon 模板](lang-course/06-phon-template.md) | 填槽後的表層與模板修改結果 |
| 07 | [enum domain](lang-course/07-enum.md) | 區分 enum 宣告與實際賦值 |
| 08 | [固定 feature 值](lang-course/08-feature-value.md) | 預覽固定 feature 值 |
| 09 | [feature forwarding](lang-course/09-forwarding.md) | 對照 filler 與構式的特徵 |
| 10 | [semantic role](lang-course/10-semantic-role.md) | 預覽遞迴語義角色 |
| 11 | [realization](lang-course/11-realization.md) | 比較 context、分支與 surface |
| 12 | [slot_features](lang-course/12-slot-features.md) | 比較本次填槽約束與原詞 |
| 13 | [constraints](lang-course/13-constraints.md) | 執行 equality 成功／衝突案例 |
| 14 | [Paradigm](lang-course/14-paradigm.md) | --paradigm 直接查看成員與身分 |
| 15 | [bundle](lang-course/15-bundle.md) | --paradigm 搭配 context 比較分支 |
| 16 | [SignApplication](lang-course/16-sign-application.md) | --inspect --application 求值自己的 expression |
| 17 | [autofill](lang-course/17-autofill.md) | 比較自動填入的成員與 trace |
| 18 | [參數化 trait](lang-course/18-generic-trait.md) | 來源填型別實參；巢狀宣告與傳遞另見 XP 範例 |
| 19 | [partial application](lang-course/19-partial.md) | --inspect 查看剩餘參數、以 --slot 補入 |
| 20 | [case](lang-course/20-case.md) | 以已套用 Sign 分支完成預覽 |
| 21 | [when](lang-course/21-when.md) | 以帶槽構式比較 when 的 feature 結果 |

<a id="learning-path"></a>
## 入門操作、概念文章、規格參考怎麼分

- **入門操作：**從 [Symbol](lang-course/00-symbol.md) 依序開始；另外需要保存演化專案時再看 [CLI 操作教學](CLI操作教學_v1.md)。CLI 教學後段的演化與查詢是另一類工作流，不會更新你正在寫的 `.lang`。
- **概念文章：**按上表接著編輯同一檔，每篇用 CLI 觀察自己的改動、錯誤與修正。
- **深入參考：**[共時語法](共時lang語法教學_v1.md#reference)、[Paradigm／SignApplication](Paradigm與SignApplication教學.md)、[進階撰寫](lang進階撰寫教學.md) 收集完整契約與綜合語法參考。它們不是另一條需要複製 checkpoint 的課程。

<a id="new-syntax"></a>
## 新語法查詢

具名音形部分見[三語可執行範例](phon-parts/README.md)：`phon: parts:`、
`{$slot.verb[head]}`、德語句框、漢語 AAB 與外部 API。

| 主題 | 分篇入口 | 深入參考 |
|---|---|---|
| 套件 export 與限定引用 | [可操作的 English 範例](package-exports/README.md) | [I31 契約](../docs/implementation/package-exports-and-qualified-names.md) |
| Paradigm 與 bundle | [14](lang-course/14-paradigm.md) → [15](lang-course/15-bundle.md) | [Paradigm 專題](Paradigm與SignApplication教學.md#autofill) |
| SignApplication、autofill、partial | [16](lang-course/16-sign-application.md) → [17](lang-course/17-autofill.md) → [19](lang-course/19-partial.md) | [操作契約](Paradigm與SignApplication教學.md#partial) |
| 未綁參數 base、Sign 值呼叫 | [過去式與部分套用](partial-value-calls/README.md) | [I37 契約](../docs/implementation/partial-base-and-value-calls.md) |
| 巢狀宣告與型別傳遞 | [可操作的 XP 範例](nested-types/README.md) | [I32 契約](../docs/implementation/nested-types-and-specialization.md) |
| Sign 與模板的成員作用域 | [可操作的成員範例](template-scopes/README.md) | [I33 契約](../docs/implementation/trait-template-consistency.md) |
| Sign 實例型別與 TP | [DP／VP 實參範例](instance-types/README.md) | [I35 契約](../docs/implementation/sign-instance-types.md) |
| 具名型別實參 | [具名綁定與巢狀傳遞](named-type-arguments/README.md) | [I36 契約](../docs/implementation/named-type-arguments.md) |
| 參數化 trait | [18](lang-course/18-generic-trait.md) | [型別參數參考](共時lang語法教學_v1.md#section-5) |
| case、when | [20](lang-course/20-case.md) → [21](lang-course/21-when.md) | [分支參考](lang進階撰寫教學.md#branches) |

<a id="lang-chapters"></a>
## 共時語法參考章節

[共時 `.lang` 語法教學](共時lang語法教學_v1.md) 的 §1–12 與附錄為語法索引和綜合案例。完整來源可存成自己的檔案，再用 preview 編輯與推導；回歸測試不是操作前置。

<a id="topic-reference"></a>
## 主題索引與進階參考

下列文件用來查完整契約、設計理由或實作差距；提案與待辦的狀態以各文件標示為準。

| 想查的主題 | 參考文件 |
|---|---|
| `.lang` 功能分工與歷史對照 | [三主幹功能與預期行為](../docs/comparison/lang三主幹功能與預期行為_v0.1.md)、[語法與資料貼合度](../docs/comparison/共時lang語法與資料貼合度_v0.1.md) |
| expression 與 typed case | [FP expression／typed case／constraint](../docs/specifications/共時lang_FP_expression_typed_case_constraint_v2.md) |
| case、when、context fragment | [分支與 context 規範](../docs/specifications/case_when與context_fragment_v2.md) |
| Sign application 與 Paradigm | [操作專題](Paradigm與SignApplication教學.md)、[Paradigm 與 SignApplication V3](../docs/specifications/Paradigm與SignApplication_V3.md) |
| constraints、一致性與排列 | [進階教學 §3](lang進階撰寫教學.md#constraints) |
| 未定案值域與 occurrence 收斂 | [進階教學 §1](lang進階撰寫教學.md#values) |
| 自訂 feature 與合法欄位路徑 | [Def 路徑封閉清單與 feature 分工](../docs/specifications/Def路徑封閉清單與feature分工_v1.0.md)、[syn feature 與單一 Sign](../docs/specifications/syn_feature與單一DeepConstruction_Sign規範_v0.1.md) |
| optional feature 與缺席錯誤 | [feature 缺席語意與 optional 標記](../docs/specifications/feature缺席語意與optional標記_v1.0.md) |
| 泛型 trait | [參數化 trait 宣告](../docs/specifications/參數化trait宣告_v0.1.md) |
| roles、$self 與 realization | [sem roles／self／phon realization](../docs/specifications/sem_roles_self_phon_realization_v1.md) |
| 引用、application 與插值 | [引用與插值語法統一](../docs/architecture/架構修補13_引用與插值語法統一_v0.1.md) |
| 套件載入與 export | [package loader v2](../docs/architecture/package_loader_v2.md)、[演化專案結構與套件載入](../docs/architecture/演化專案結構與套件載入_v0.1.md) |
| 標準構式庫與英語庫 | [std/cxg 與標準英語參考庫](../docs/comparison/lib_std_cxg與標準英語參考庫_v0.1.md) |
| Grambank traits | [Grambank 預設 traits](../docs/comparison/std_Grambank預設traits_v0.1.md) |
| 現有功能限制 | [待辦清冊](../docs/implementation/待辦清冊_P72-P96_v0.1.md)、[測試案例總索引](../docs/verification/測試案例集總索引_v0.1.md) |

<a id="phonology"></a>
## 音系延伸教學

這組教學位於 Tshiatūn submodule，範例使用獨立 `.qy` 檔。
`.lang` 的 phon 端會使用同一音變引擎；嵌入位置與 Sign 組合請搭配
[共時教學 §8](共時lang語法教學_v1.md#section-8)閱讀。

| 教學 | 內容 |
|---|---|
| [音變教學總目錄](../tshiatun/tutorial/README.md) | `.qy` 執行方式與學習順序 |
| [1. 最小規則](../tshiatun/tutorial/01-最小規則.md) | 宣告與第一條置換規則 |
| [2. 環境與特徵](../tshiatun/tutorial/02-環境與特徵.md) | 詞界、特徵矩陣、否定與變數 |
| [3. 旋律層與聲調](../tshiatun/tutorial/03-旋律層與聲調.md) | floating melody、lexical accent 與 spell-out |
| [4. Lexurgy 匯入](../tshiatun/tutorial/04-Lexurgy-匯入.md) | 匯入方式與支援邊界 |
| [5. stage 與結構邊界](../tshiatun/tutorial/05-stage與結構邊界.md) | stem／word／phrase、結構標記與 sandhi |

完整音變契約見[語法規格](../docs/specifications/02_語法規格_v0.3.md)
與[執行語意規格](../docs/specifications/04_執行語意規格_v0.1.md)。

<a id="examples"></a>
## 可修改的操作路線

- [六種主要功能](preview-demos/README.md)：在同一檔案累積填槽、轉送、realization、角色、Paradigm 與約束。
- [套件與型別](scoped-types/README.md)：六篇單概念操作，使用同一 checkout 的 CLI。
- [語義與語用](sem-prag-encoding/README.md)：極性、語力、語體各一篇，輸入由 CLI 提供。

回歸測試屬於[開發驗證](../docs/verification/README.md)，不是讀者修改語言後必須滿足的固定答案。語法長篇是參考索引，初學操作依上方分篇課程進行。
