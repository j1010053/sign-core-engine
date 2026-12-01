# `.lang` 進階撰寫教學

[返回教學目錄](README.md) · [分篇課程](README.md#course) · [共時語法參考](共時lang語法教學_v1.md)

Paradigm、帶參數成員與 partial application 的完整課程見
[Paradigm 與 SignApplication 專題](Paradigm與SignApplication教學.md)。

本篇是多概念**查詢參考**，不是下一個要整份貼上的課程章節。分篇入口見
[候選與固定值](lang-course/08-feature-value.md)、[case](lang-course/20-case.md)、
[when](lang-course/21-when.md)、[constraints](lang-course/13-constraints.md)和
[realization](lang-course/11-realization.md)。每個標記為完整範例的 `lang` 區塊都獨立載入，
由 [tutorial_examples.rs](../crates/language/tests/tutorial_examples.rs) 直接抽取；
測試中的變體負責驗證失敗與邊界，不需要把不同區塊串成同一份來源。這些測試
使用文中的固定片段；自己的來源則使用[來源預覽](引擎預覽與修改比較.md)。

## 目錄

- [1. 宣告域、候選值與繼承](#values)
- [2. case 與 when 的實際差異](#branches)
- [3. constraints：檢查一致性與排列](#constraints)
- [4. realization：用規則派生音段](#realization-rules)
- [5. 在 .lang 內放音系規則](#phonology)
- [6. 義項、衍生邊與來源資訊](#senses)
- [7. SlotMap、引用與 trait block 速查](#interfaces)
- [8. 套件、錯誤排查與支援邊界](#boundaries)
- [9. 涵蓋與驗證對照](#coverage)

<a id="values"></a>
## 1. 宣告域、候選值與繼承

`number = enum(singular, plural)` 宣告合法 domain；`number = singular` 選定一值；
`number = singular | plural` 表示這個 Sign 的候選尚未收斂，不是隨機抽樣，
也不是兩份 Sign。候選必須全部在 domain 裡，重複候選會被拒絕。

並列父 trait 的 feature 值依 I30 取候選聯集。父 trait 內的祖先覆寫先各自完成；
Sign 本地顯式值仍優先。feature 的 domain 宣告和候選賦值是兩回事：要限制使用值，
用賦值或 occurrence 約束，不要為每種屈折重新宣告不同的同名 domain。

完整範例：`fish` 可在兩個不同構式裡分別取單數與複數；`one` 不能被強改成複數。

<!-- conlang-test: candidate-narrowing -->
```lang
Symbol a
Class vowel {a}

trait TutorialNumbered:
    syn:
        feature:
            number = enum(singular, plural)

sign fish:
    belongs TutorialNumbered
    syn:
        feature:
            number = singular | plural
    phon:
        /a/

sign one:
    belongs TutorialNumbered
    syn:
        feature:
            number = singular
    phon:
        /a/

sign SingularNP:
    syn:
        slots:
            item [TutorialNumbered]
        slot_features:
            item.number = singular
    phon:
        /{$slot.item}/

sign PluralNP:
    syn:
        slots:
            item [TutorialNumbered]
        slot_features:
            item.number = plural
    phon:
        /{$slot.item}/
```

以 `SlotFiller::sign("item", "fish")` 分別推導 `SingularNP`／`PluralNP`，
surface 都是 `a`，但 `token.fillers` 裡的 `syn.number` 分別是 singular／plural。
來源 `fish` 仍保留兩個候選。把 `one` 填入 `PluralNP` 得到衝突；約束是求交，
不會覆寫不相容的固定值。這也是為什麼不能只檢查 surface。

`slot_features` 同批右值先讀 frozen probe，再整批驗證提交。多處繼承的同一
slot.feature 字面約束可合併候選；涉及引用的衝突不能靠順序決勝，應由作者
消除歧義。契約見 [slot feature 合併測試](../crates/language/tests/slot_feature_binding_merge.rs)。

<a id="branches"></a>
## 2. case 與 when 的實際差異

| 寫法 | 行為 |
|---|---|
| `case:` + 完整 guard | 第一個 Matched 分支；fallback 是 `base:` |
| `case $self.syn.number:` + `== singular:` | 對單一顯式欄位做 scalar 比較 |
| `case [syn.number, ...]:` + `[singular, ...]:` | bundle 比較，非 `_` 欄全須匹配 |
| `when:` + guards | 所有 guard 讀合併前 snapshot，再按來源序合併命中 fragment；零命中用 `else:` |
| `NAME =` + 縮排 `case:` | 一個 feature 的鍵控求值；不是 `NAME =>` + 多行 case |
| 單行 `NAME => EXPR` | 累積規則；`then` 可讀到前一步已提交值 |

所有 case 寫法都遵守必要 feature 缺值為 Error；optional 缺值與未定案候選不等於
任何單一常量。bundle `_` 不讀該欄。Error 不進 fallback，已選分支執行失敗也不
回頭挑下一支。`base:` 要在最後；Paradigm 的 base 必須有成員 application，不能留白。

feature 與 phon 的巢狀 case 在直接推導、stored filler 和 token filler 使用相同控制流程，
包含缺值檢查與內層分支 trace。空白 base 仍保留原有基底；新的預設控制語法尚未加入。
實作邊界與反例見 [I34](../docs/implementation/case-evaluation-unification.md)。

完整範例：第一支改了 outcome，第二支仍看見舊的 base，因此 `leaked` 保持 no；
第三支也命中，最終 outcome 為 second。Sem 可讀 finalized Syn，Prag 再讀 Sem。應觀察完整 `derive` 的 token；單獨 `evaluate_sign`
不是這段 fragment 與 token 規則流程的完整結果。

<!-- conlang-test: frozen-when -->
```lang
Symbol a
Class vowel {a}

sign seed:
    phon:
        /a/

sign cumulative:
    syn:
        slots:
            input [*]
        feature:
            trigger = enum(on, off)
            trigger = on
            outcome = enum(base, first, second, fallback)
            outcome = base
            leaked = enum(no, yes)
            leaked = no
        when:
            $self.syn.trigger == on:
                feature:
                    outcome = first
            $self.syn.outcome == first:
                feature:
                    leaked = yes
            $self.syn.trigger == on:
                feature:
                    outcome = second
            else:
                feature:
                    outcome = fallback
    sem:
        feature:
            selected = enum(base, first, second, fallback)
            selected => $self.syn.outcome
    prag:
        feature:
            reported = enum(base, first, second, fallback)
            reported => $self.sem.selected
    phon:
        /{$slot.input}/
```

**目前路徑限制：**若把本例改為無 slots 的 cumulative 詞條，再把它當 stored filler
傳入 Readback，實測這份維度 `when` 沒有套用，三維仍是 base。這是現行實作差距，
不是 `when` 的預期語意；測試 `documented_stored_when_limit_is_visible_in_the_full_filler_path`
記錄此現況。需要此行為時沿本例的有槽構式推導，再把已完成 token 作 filler。

推導時將 seed 填入 input；把 trigger 改為 off，零命中走 fallback。Sign 層的 fragment 可以展開 trait；
Syn／Sem／Prag fragment 只能放自己的維度內容，不能直接 mount trait。
`when` 不能回傳完整 Sign application，也不開放 phon／feature scalar／role scalar。
完整 application 與型別化分支見 [FP 規範](../docs/specifications/共時lang_FP_expression_typed_case_constraint_v2.md)。

<a id="constraints"></a>
## 3. constraints：檢查一致性與排列

`constraints:` 放在 Sign body，與 `syn:`／`phon:` 同層。它檢查已構成的值，
不會自動改 feature 或重排 slots。要把格位向下分配請用 `slot_features:`。

完整範例：兩個 filler 的 number 必須相同，head 必須在 tail 前面且相鄰。

<!-- conlang-test: binary-constraints -->
```lang
Symbol a
Class vowel {a}

trait TutorialAgreementItem:
    syn:
        feature:
            number = enum(singular, plural)

sign one:
    belongs TutorialAgreementItem
    syn:
        feature:
            number = singular
    phon:
        /a/

sign many:
    belongs TutorialAgreementItem
    syn:
        feature:
            number = plural
    phon:
        /a/

sign pair:
    syn:
        slots:
            head [TutorialAgreementItem]
            tail [TutorialAgreementItem]
    phon:
        /{$slot.head} {$slot.tail}/
    constraints:
        equal($slot.head.syn.number, $slot.tail.syn.number)
        before($slot.head, $slot.tail)
        adjacent($slot.head, $slot.tail)
```

head／tail 都填 `one` 時得到 `a a`；一個 one、一個 many 會失敗。
把模板改為 tail 在前也會失敗，即使兩個 surface 字串看起來一樣。
`equal` 要求相容的 effective enum domain 與 concrete 值；缺少必要 filler 的 partial
value 可以保留待檢查條件，但需要飽和結果的 `derive` 不能把必填 slot 留空。

引用必須顯式寫 `$slot.head`；舊 `before(head, tail)` 會被拒絕。scalar 規則另有
`unify(lhs, rhs)`／`require(lhs, rhs)` 值運算：讀取值皆相同才回傳該值，
不同值為 Error；`unify` 讀到合法缺席時 Unmatched，`require` 則把缺席升為 Error。
必要 feature 的 P75 Error 不會被 unify 改成 Unmatched。運算元須是合法的顯式引用；
與以上結構 constraints 的型別／排列檢查不同，參考[欄位讀取限制](../docs/specifications/Def路徑封閉清單與feature分工_v1.0.md)。

<a id="realization-rules"></a>
## 4. realization：用規則派生音段

可派生屈折在 realization 分支寫音段規則；補充形以 Paradigm 選獨立 Sign，
槽的排列放在構式深層模板。分支只放規則，base 一律是 Sign 的深層模板；
空分支（如 `base:`）表示沒有音段變換。分支內寫 `/…/` 模板會得到
`REALIZATION_TEMPLATE_FORBIDDEN`（I40；英文庫遷移期為 Warning，之後升為 Error）。

不受範疇條件控制的規則不必包成 case：直接寫在 Sign 自己的 `phon:` 底下（I39）。
這些局部規則與分支規則一樣逐層套用：Sign 不論是推導根節點還是填入別的構式，
都依「模板展開 → 局部規則 → 命中分支的規則」實現自己的產物，再交給外層。

完整範例：`stem` 構式把 input 的 a 在 past 下變成 e；present 保留 a。

<!-- conlang-test: realization-rules -->
```lang
Symbol a
Symbol e
Class vowel {a, e}

sign atom:
    phon:
        /a/

sign stem:
    syn:
        slots:
            input [*]
        feature:
            tense = enum(present, past)
    phon:
        /{$slot.input}/
        realization:
            case [syn.tense]:
                [past]:
                    a => e
                base:

sign wrapper:
    syn:
        slots:
            item [*]
    phon:
        /{$slot.item}/
```

以 `DerivationContext::new().feature(Dim::Syn, "tense", "past")` 推導 stem，並傳入
`SlotFiller::sign("input", "atom")`，結果 e；
present 結果 a。兩者 deep SignId 相同，來源只宣告 tense domain，推導不把 context 寫回來源。
`DerivationContext` 不會替既存 `present | past` 候選做 occurrence 求交；這裡刻意
不寫固定值或候選賦值。filler 候選收斂請用 §1 的 `slot_features`。
把已推導的 past token 放入 wrapper，內層的 realized phon 供外層使用。
stored filler 路徑也會執行自己的 realization；測試變體將 stem 改為無 slot 的 `/a/`
詞條、固定 past，再填入 wrapper，
驗證 occurrence 記錄為 e，而非回退成 deep a。

需要增添音段時寫插入規則（例如 `* => er / _ #`），多音段實現須寫成單一 token
（`er` 而非 `e r`，P95）。局部規則與 realization 規則逐層在槽展開後執行；
global trait 的一般 `@stage` 音變在末端 Tshiatūn pipeline 對整個片語執行一次，
兩種次序不要混用。詳細契約見[realization 規則分支](../docs/implementation/realization收縮與規則分支_v0.1.md)。

<a id="phonology"></a>
## 5. 在 `.lang` 內放音系規則

頂層放 inventory／音系宣告，`global trait` 的 `phon:` 放語言共用規則，
Sign 的 `phon:` 保存 deep form。整份有效語言最多一個 global trait；不需要自動
模板時可以省略。global 的 phon 規則集中進 grammar 一次。

完整範例：deep `/pa/` 經 stem 規則得到 surface `ba`，來源仍然是 `/pa/`。

<!-- conlang-test: global-phonology -->
```lang
Feature Type(*cons, vowel)
Symbol p [cons]
Symbol b [cons]
Symbol a [vowel]
Class vowel {a}

global trait TutorialPhonology:
    phon:
        p => b @stage stem

sign word:
    phon:
        /pa/
```

| 需求 | 寫法／教材 |
|---|---|
| 音段特徵 | 頂層 `Feature` 與 Symbol 的 `[feature]`；與 Syn／Sem／Prag 的小寫 `feature:` 不同 |
| 母音類別 | `Class vowel {a}` 等 inventory 分類 |
| 聲調與浮游旋律 | `Melody tone {H, M, L} anchor mora`；見[聲調 .lang 範例](../crates/language/tests/fixtures/8_1_tonogenesis.lang) |
| 顯示與預設聲調 | `Spell-out:`；見同一聲調範例，以及[旋律層教學](../tshiatun/tutorial/03-旋律層與聲調.md) |
| 規則階段 | `@stage stem`／`word`／`phrase`；見[stage 與邊界](../tshiatun/tutorial/05-stage與結構邊界.md) |
| 詞界與詞素接縫 | 模板空白建立詞界；`/{$slot.root}+{$slot.suffix}/` 的 `+` 要手寫，slot 本身不自動建立接縫 |
| 鼻化、補償性延長、ATR、Bantu | [8.1–8.6 驗證對照](../docs/verification/測試案例集總索引_v0.1.md)，測試入口 `dual_track.rs` |

`+` 是結構標記，可保留在表層註記；不應把它當成普通待刪字元。
音系完整宣告（含 Prosody／distribution）查[音變語法規格](../docs/specifications/02_語法規格_v0.3.md)
與 [lang surface 測試](../crates/language/tests/lang_surface.rs)。

<a id="senses"></a>
## 6. 義項、衍生邊與來源資訊

`sem.senses` 保存具名義項，`sem.edges` 保存義項間的衍生關係；role 保存論元，
typed feature 保存自訂有限值，不要以 `sem.gloss` 或任意裸欄位代替。

完整範例：book 有 core／log 兩個義項，log 由 core 以 metonymy 衍生。

<!-- conlang-test: sense-network -->
```lang
Symbol b
Symbol o
Class vowel {o}

sign book:
    provenance = grammaticalized
    lifecycle = active
    entrenchment = 0.5
    lexicalized = true
    phon:
        /bo/
    sem:
        senses:
            core = BOOK
            log = LOGBOOK
        edges:
            log from core metonymy opaque
```

把 book 填入下方 Readback，surface 為 bo；filler 的 semantic node 有兩個 senses 與一條 edge；
canonical dump／reparse 保留這些來源資料。省略 opaque 的預設是 transparent。
可用衍生種類與錯誤案例見[義項網絡測試](../crates/language/tests/sense_network.rs)。

`origin = sign(proto)` 可記錄來源引用（需配合實際來源）；entrenchment／lexicalized
是共時資料，寫入數字不代表引擎會自動模擬頻率增長或語法化。年代、語料證據、
使用事件與演化歷史由各自資料層保存，不塞入這些欄位。

<a id="interfaces"></a>
## 7. SlotMap、引用與 trait block 速查

| 操作 | `.lang` 片段 | 說明 |
|---|---|---|
| 保留 | `map head preserve` | 保留既有 slot |
| 改名 | `map head rename nucleus` | 改變對外 filler 介面名稱，依映射連回內部 slot |
| 預設填入 | `map det autofill article` | 以 stored Sign 提供預設；callable 例子為 `map copula autofill BE()` |
| 內部化 | `map det internalize` | 從外部介面收起；要有內部可用的 filler 安排 |
| 必填 | `map head optional false` | 設為 required，不能以空 filler 略過 |

完整組合來源見 [synchronic_complete.lang](../crates/language/tests/fixtures/synchronic_complete.lang)，
該 fixture 原本用於語法與組合層測試；若要沿完整 phon 管線執行，請在 Symbol
宣告後補 `Class vowel {a}`，再以 `SlotFiller::sign("nucleus", "dog")` 推導 NP，
預期 surface 為 ad、profile role 的 concept 為 DOG。完整入口已納入本篇測試。
映射契約見 [lang_surface.rs](../crates/language/tests/lang_surface.rs)。
普通 stored autofill 與 deferred Paradigm autofill 分別有測試；後者先從 consumer probe
取得 bundle，不是替每個 slot 自動製造一份不同的 case 選擇 context。

`$slot.head.syn.number` 讀欄位，`{$slot.head}` 在 phon／role context 嵌入對應內容。
自己的 phon 或 role 不能嵌入 `{$self}`；向另一 callable 傳 `$self` 則可合法。
不得使用舊 `{head}`。application 具名參數的 canonical 是 `name: value`，
多參數必須具名；舊 `=` 參數分隔符仍接受並正規化，但新文件應用 `:`。

完整範例：兩塊都列出，第一塊供給 phon，第二塊供給 semantic feature。

<!-- conlang-test: indexed-mount -->
```lang
Symbol a
Class vowel {a}

trait TutorialBlocks:
    phon:
        /a/
    ==
    sem:
        feature:
            kind = enum(entity)
            kind = entity

sign atom:
    belongs TutorialBlocks
    TutorialBlocks[0]
    TutorialBlocks[1]
```

刪掉 `TutorialBlocks[1]` 會編譯失敗；現行索引式 mount 不能只挑子集。
普通空 trait block 可寫 `pass` 表示刻意留白；`marker trait` 是永不帶內容的
分類契約，兩者不同。trait 內容供給的終局提案與尚未裁定合併細節仍需查現況，
不能把「分類」與「展開位置」混成一個機制。

<a id="boundaries"></a>
## 8. 套件、錯誤排查與支援邊界

無槽詞條可直接用 `cargo run -p conlang-cli -- preview my-language.lang --sign book` 完整推導。
下方 Readback 是語義角色的補充參考，不是讀取詞條的必備包裝：

<!-- conlang-test: readback -->
```lang
sign Readback:
    syn:
        slots:
            item [*]
    sem:
        roles:
            referent [*]
            referent = {$slot.item}
    phon:
        /{$slot.item}/
```

`.lang` 不寫 `import`／`use`，不使用套件內部檔案路徑作引用。`compile_system`
載入 enabled std；選自然語言庫走 `compile_with_libraries`／`LibrarySpec`。
使用 `preview FILE.lang --project DIRECTORY --sign NAME` 載入自己專案的套件，參見[套件操作](scoped-types/01-exports.md)，
以及[套件載入規範](../docs/architecture/package_loader_v2.md)的 code／data／config／exports 結構。
套件匯入設定屬 project 層，不能搬進 `.lang` 當關鍵字。

| 症狀 | 優先檢查 |
|---|---|
| parse 失敗 | 無舊 schema 標頭、冒號縮排、顯式 `$slot`／`$self`、feature case 使用 `=` |
| FEATURE_UNDECLARED／非法 Def 路徑 | 自訂欄位先放 Syn／Sem／Prag 的 `feature:` 宣告 |
| FEATURE_VALUE_OUT_OF_DOMAIN | 每個候選是否都在 enum domain |
| P75 缺值錯誤 | 必要 feature 是否確實有值；只有語意允許缺值時才加 `?` |
| slot／role 類別錯誤 | category 是否存在，filler 是否屬於該 trait，required role 是否已綁定 |
| occurrence 衝突 | 固定值與 slot_features／DerivationContext 是否交集為空 |
| surface 不如預期 | 先查 token 四維、cases／occurrences／realization，再看末端 phon_steps |
| replay digest 不符 | 對照來源、identity sidecar 與 library lock；使用重生工具，不手改雜湊 |

目前仍需注意：`.phon.surface` 與跨界唯讀範圍是提案；phon `when` 不支援；
任意高階型別與上游 capture 不在本篇可用語法。`/{atom().phon.ret}/` 雖有
application projection 表面，零參 stored Sign 的此路徑目前會被拒絕，不能用它
替代一般 slot 插值。特定庫的 Paradigm 遷移與剩餘功能見
[待辦清冊](../docs/implementation/待辦清冊_P72-P96_v0.1.md)。

<a id="coverage"></a>
## 9. 涵蓋與驗證對照

本輪範圍是 `.lang` 撰寫教學與既有 CLI／`.chg` 教材的可操作性。引擎模型為
有限 Language／四維 Sign、snapshot 約束與規則、Syn→Sem→Prag→phon 推導；
source 與 runtime token 分離，stable NodeId／SignId、trace 與 sidecar 保存身分。
共時推導採決定性入口；抽樣、歷史 State、接觸與族群模型不混入推導步驟。
`.chg` 四原語只編輯 caller source；Lexurgy 匯入與獨立 `.qy` 由 Tshiatūn 教材負責。

| 能力 | 教學入口 | 行為證據 |
|---|---|---|
| 最小 sign、enum、Then | 主教學 §1、2、6 | `tutorial_examples`：直接抽取、編譯、讀取求值結果 |
| 四維、roles、格位重跑 | 主教學 §3、4、9 | 同測試：dogs run、recursive roles、occurrence trace 與決定性 |
| 泛型與 bounds | 主教學 §5 | 同測試：合法與 scope／bound 反例 |
| case／bundle／Paradigm | 主教學 §6、7 | 同測試與 `case_condition_parity`／`paradigm_v3`：選中成員身分、缺值與 fallback |
| 候選聯集與求交 | 本篇 §1 | 同測試與 `undecided_feature_value`：局部收斂、來源不變、空交集失敗 |
| when／維度順序 | 本篇 §2 | 同測試：構式 snapshot 不洩漏、Sem／Prag 結果；無槽 stored filler 差距另列 |
| 結構約束 | 本篇 §3 | 同測試：相符、值衝突、反向排列、缺少 filler |
| realization／音系 | 本篇 §4、5 | 同測試與 `filler_realization_rules`／`dual_track`：直接、stored／token filler 與來源不變 |
| 義項、metadata、canonical | 本篇 §6 | 同測試與 `sense_network`：義項／邊與 round trip |
| SlotMap／mount／pass | 本篇 §7 | 同測試、`construction_semantics`、`pass_and_marker` |
| library／identity／JSON | 主教學 §10、12與本篇 §8 | `package_injection`、`identity_sidecar`、`sem_roles_realization` |
| `.chg`／CLI／重建 | 對應獨立教學 | `tutorial_chg`、CLI `tutorial`、`english_grammar_reconstruct` |

讀者的編輯驗證使用 [CLI 預覽](引擎預覽與修改比較.md)；上表是開發者的回歸證據索引，不是學習步驟或自訂語言的固定答案。
