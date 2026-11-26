# 共時 `.lang` 語法教學 v1

[返回 `.lang` 教學目錄](README.md)

## 本篇目錄

- [先到分篇實作課](#course)
- [語法參考與綜合案例](#reference)
- [1. 最小 form–meaning pairing](#section-1)
- [2. enum feature 與規則](#section-2)
- [3. slots、格位分配與 occurrence](#section-3)
- [4. semantic frame 與 recursive roles](#section-4)
- [5. 參數化 trait](#section-5)
- [6. `$slot`／`$self`、Then 與 Else](#section-6)
- [7. SignApplication 與 Paradigm](#section-7)
  - [7.1 Sign 是可 partial apply 的函式值](#section-7-1)
  - [7.2 Paradigm：依 bundle 選一個真正的 Sign](#section-7-2)
- [8. 一個 deep sign，多個 surface realization](#section-8)
- [綜合案例：plural NP → clause](#section-9)
- [10. library、export 與 caller override](#section-10)
- [11. 用自己的來源推導](#section-11)
- [12. diagnostics、Semantic JSON 與 `.lang`／`.chg` 邊界](#section-12)
- [附錄 A：canonical grammar 導覽](#appendix-a)
- [附錄 B：可編輯 Node 與不入 `.lang` 的資料](#appendix-b)

**使用方式：**從 `sign-core-engine/` 執行文中的 Cargo 命令。現行 `.lang` 不需要
schema 標頭，舊 `schema conlang.lang/v2` 會被拒絕；以冒號和一致縮排表示區塊，
註解使用 `/* … */`。逐步操作已移至[分篇實作課](README.md#course)；本頁保留語法
參考與綜合案例，**不是**要求初學者把其中片段自行拼接。

本文以現行來源及測試為準；進階缺漏補充見[進階撰寫教學](lang進階撰寫教學.md)，
涵蓋 constraints、未定案值域、when、realization 規則、音系、義項與 SlotMap。

`.lang` 保存 deep grammar；一次推導的 context、derived token、surface、ChangeSet、歷史 State 與 LLM 對話都不寫回 `.lang`。

<a id="course"></a>
## 先到分篇實作課

第一次學習請從[分篇課程目錄](README.md#course)開始；每篇只處理一個新概念，沿用讀者自己的 `my-language.lang`。本頁以下保留既有語法說明與綜合案例，作為**查詢參考**，不是要照章複製的累積操作。

自己的來源可透過[來源預覽](引擎預覽與修改比較.md)完成推導與比較；
`init`／`lexicon` 則用於專案快照與查詢，編輯來源不會同步舊專案。下文 Rust 範例是固定的語意示例。

<a id="reference"></a>
## 語法參考與綜合案例

以下原有章節保留為「查為什麼」與深入案例。它們可能使用同名定義、前置條件或刻意
失敗範例；學習時以[分篇課程](README.md#course)中自己的工作檔為主，不要把下列
所有區塊串成同一份檔案。

<a id="section-1"></a>
## 1. 最小 form–meaning pairing

`Symbol` 與 `Class` 建立音系 inventory。`trait` 是可繼承契約，`sign` 是可儲存或可套用的符號。四維固定為：`phon + syn` 是 form pole，`sem + prag` 是 meaning/function pole；沒有同義的 `form:` 或 `meaning:` 包裝。

<!-- conlang-test: first-sign -->
```lang
Symbol d
Symbol o
Symbol g
Class vowel {o}

trait TutorialEntity:
    belongs Semantic

sign dog:
    belongs TutorialEntity
    phon:
        /dog/
    sem:
        feature:
            kind = enum(canine)
            kind = canine
```

`belongs` 指向同一套維度中立 ontology，可有多個父 trait。feature 值依 I30
逐包解析：每個直接父 trait 先解完自己的祖先覆寫，並列父 trait 的不同候選取聯集；
Sign 本地顯式值優先。不能用距離、belongs 順序或 package priority 替並列 feature
挑一個答案。宣告、slot／role 契約與一般 Def 各有自己的合併規則；詳見
[進階教學 §1](lang進階撰寫教學.md#values)。

<a id="section-2"></a>
## 2. enum feature 與規則

資料欄位必須先宣告：`number = enum(...)` 是 domain，`number = plural` 是值，`target => expression` 是規則。`$self` 唯讀；規則只能寫自己所在維度。執行順序是 Syn→Sem→Prag，所以 Sem 可讀 finalized Syn，Prag 可讀 finalized Syn/Sem。

宣告尾綴 `?`（如下例的 `case`）表示**這條 feature 可以沒有值**——和 `slot NAME [C]?`、`role NAME [C]?` 的 `?` 是同一個意思，一律寫在宣告處。沒有 `?` 的 feature 若在讀取時沒有值，是執行期錯誤而不是靜默跳過；下面的 `case` 之所以要 `?`，是因為它由外層構式在組合時填入（見 §3 的 `slot_features:`），詞條自己不一定有。

<!-- conlang-test: enum-feature -->
```lang
trait TutorialNominal:
    syn:
        feature:
            number = enum(singular, plural)
            case = enum(nominative, accusative)?

sign plural-dog:
    belongs TutorialNominal
    syn:
        feature:
            number = plural
    sem:
        feature:
            count = enum(singular, plural)
            count => $self.syn.number
```

guard 的 equality 使用 `==`：`$self.syn.number == plural`。分類判斷則用 `$self == [TutorialNominal]`。guard 有 Matched／Unmatched／Error；Error 不會落入 Else，Then 遇 Error 保留先前已提交步驟並中止分支。

trait 可以 `==` 分成多個、由 0 起算的 block。`Parent[1]` 在該位置展開第 1 塊，
但現行編譯器要求**索引式 mount 列齊全部 block**，不能只選其中一塊；裸 `Parent`
或 `Parent[]` 展開全部。`belongs Parent` 是分類關係，不等於索引選擇。
package 載入順序仍是 dependency→std→natural→plugin→caller；這不改變上面
I30 的並列 feature 候選聯集契約。slot 可沿繼承鏈合法收窄、不能放寬；不能把
所有同名 slot 都說成衝突，也不能用 priority 掩蓋不相容契約。

<a id="section-3"></a>
## 3. slots、格位分配與 occurrence

`slot` 表示構式論元；`?` 是 optional，`[*]` 接受任意 sign。格位由 governor construction 的 `slot_features` 分配給名詞 occurrence，而不是永久改寫 noun sign。

<!-- conlang-test: slots-occurrence -->
```lang
sign TutorialClause:
    syn:
        slots:
            subject [TutorialNominal]
            object [TutorialNominal]?
        slot_features:
            subject.case = nominative
            object.case = accusative
    phon:
        /{$slot.subject} {$slot.object}/
```

RHS 也可讀 `$slot.predicate.syn.assigned_case`。同批 RHS 全部讀 frozen probe，不受書寫順序影響；完整驗證後才原子提交。stored sign 從 effective base、derived token 從 `DeepTokenState` 重跑 Syn→Sem→Prag，再重選 filler realization。`SlotMap` 的 preserve／rename／autofill／internalize／optional 同時有 Rust API 與平坦 `.lang` 表面（[操作速查](lang進階撰寫教學.md#interfaces)），例如 `map head rename nucleus`、`map head optional false`；V3 的 `autofill` 另可接受 `Paradigm()` 這類 callable application。

<a id="section-4"></a>
## 4. semantic frame 與 recursive roles

Frame 身分用 trait；結構論元用 `roles:`。宣告是 `role [Trait]?`，binding 是 `role = {$slot.NAME}`。required role 在 saturated derive 前必須填滿，filler category 也必須符合。

<!-- conlang-test: semantic-roles -->
```lang
trait TutorialTransferFrame:
    sem:
        roles:
            agent [TutorialEntity]
            theme [TutorialEntity]
            recipient [TutorialEntity]?

sign TutorialGiving:
    belongs TutorialTransferFrame
    syn:
        slots:
            giver [TutorialEntity]
            gift [TutorialEntity]
    sem:
        roles:
            agent = {$slot.giver}
            theme = {$slot.gift}
    phon:
        /{$slot.giver} {$slot.gift}/
```

`SemNode` 保存 types、typed features、recursive roles 與 provenance。`SemanticDocumentV1` 以 `conlang.semantic/v1` JSON 輸出／匯入 detached semantic value，未知 schema、trait、feature、role 或欄位均拒絕；它是未來 LLM 介面邊界，不是 provider API。

<a id="section-5"></a>
## 5. 參數化 trait

前面的 slot 與 role 都把 constraint 寫死（`[TutorialNominal]`、`[TutorialEntity]`）。如果多個 trait 只差在 constraint 類別，可以用 **type parameter** 把類別變成參數，由 `belongs` 提供具體值。

```lang
trait TutorialAgreement<C, T>:
    syn:
        slots:
            controller [C]
    sem:
        roles:
            target [T]?
```

`<C, T>` 是宣告；使用時在 `belongs` 提供具體類別：

```lang
sign TutorialSVA:
    belongs TutorialAgreement<TutorialNominal, TutorialPredicate>
    TutorialAgreement
```

展開後 slot `controller` 的 constraint 變成 `[TutorialNominal]`，role `target` 變成
`[TutorialPredicate]`——slot 與 role 使用同一套型別參數規則，和手寫一模一樣，
但只定義一次。

**trait 之間的傳播**：一個 trait 可以只填部分參數，剩下的向上傳播給使用者：

```lang
trait TutorialSubjectAgreement<T>:
    belongs TutorialAgreement<TutorialNominal, T>
    TutorialAgreement
```

`TutorialSubjectAgreement` 把 `C` 固定為 `TutorialNominal`，但 `T` 仍是參數。sign 使用時填入最後一個：

```lang
sign TutorialSVA2:
    belongs TutorialSubjectAgreement<TutorialPredicate>
    TutorialSubjectAgreement
```

parameter 也可以加上 bound：`<C: TutorialEntity>` 表示 `C` 只接受
`TutorialEntity` 或其子類型。參數只在**宣告它的同一個 trait** 裡有效：大寫開頭
不會自動變成參數，另一個 trait 恰好宣告同名參數也不算；拼錯的具體 category
仍會得到 `SLOT_UNKNOWN_CATEGORY` 或 `ROLE_UNKNOWN_CONSTRAINT`。

trait 把自己的自由參數傳給另一個泛型 trait 時，外層 bound 必須等於或窄於內層
要求。換句話說，`T: TutorialNominal` 可以傳給要求 `C: TutorialEntity` 的位置，
但無 bound 的 `T` 或更寬的 `T: Semantic` 不行，會得到
`TYPE_PARAM_BOUND_VIOLATION`。

下面是可直接驗證的完整正例；`T: Predicate` 比內層要求的 `Entity` 更窄：

<!-- conlang-test: parameterized-trait-scope -->
```lang
trait TutorialGenericEntity:
    pass

trait TutorialGenericNominal:
    belongs TutorialGenericEntity
    TutorialGenericEntity

trait TutorialGenericPredicate:
    belongs TutorialGenericEntity
    TutorialGenericEntity

trait TutorialAgreement<C: TutorialGenericEntity, T: TutorialGenericEntity>:
    syn:
        slots:
            controller [C]
    sem:
        roles:
            target [T]?

trait TutorialSubjectAgreement<T: TutorialGenericPredicate>:
    belongs TutorialAgreement<TutorialGenericNominal, T>
    TutorialAgreement

sign TutorialSVA:
    belongs TutorialSubjectAgreement<TutorialGenericPredicate>
    TutorialSubjectAgreement
    phon:
        /{$slot.controller}/
```

反例中，未宣告的 `MisspelledCategory` 不會因為大寫就被放行：

<!-- conlang-test: parameterized-trait-invalid-scope -->
```lang
trait Schema<C>:
    syn:
        slots:
            head [MisspelledCategory]
    sem:
        roles:
            referent [OtherParam]
```

而無 bound 的外層參數不能保證符合內層要求：

<!-- conlang-test: parameterized-trait-invalid-bound -->
```lang
trait TutorialBoundEntity:
    pass

trait Inner<C: TutorialBoundEntity>:
    syn:
        slots:
            head [C]

trait Outer<T>:
    belongs Inner<T>
    Inner
```

`marker trait` 是沒有內容的分類契約，現在可以帶型別參數，例如 `marker trait Bar<T>:`；
具體類型會保留實參身分。巢狀宣告與傳遞見 [XP 範例](nested-types/README.md) 和 [I32](../docs/implementation/nested-types-and-specialization.md)。
`global trait` 不能有 type parameter。`marker` 與 `global` 互斥，同一個 trait
不能同時具有兩種旗標，違反時是 `TRAIT_GLOBAL_MARKER_CONFLICT`。

`global trait` 是唯一會自動套用的模板，一份有效語言最多只能選一個。選擇是顯式的：
把要自動套用者寫成 `global trait`，其他可選模板仍寫成普通 `trait`，再由個別 Sign
以 `belongs`／mount 使用。若兩個宣告都寫成 `global trait`，不是依名稱或書寫順序猜測，
而是回報 `GLOBAL_TRAIT_SELECTION_REQUIRED`；不需要全域模板時則可以完全不宣告。
自動套用不只指音變：global 裡的 slot、feature／role 宣告、預設值與
syn／sem／prag 規則都會進每個 Sign 的有效內容，因此普通 trait 的規則也能直接讀取
global 宣告的 slot 或寫入其 feature。值衝突時是 global < 個別 `belongs` trait < Sign
本地值。global 及其祖先的 phon 規則則集中進全域 grammar 一次，不會再對每個 Sign
當局部音系重跑。

<a id="section-6"></a>
## 6. `$slot`／`$self`、Then 與 Else

規則左側永遠寫目前維度；RHS 與 guard 才能唯讀 `$self` 或 frozen `$slot`。`Else` 是 first-match fallback，各分支看同一輸入；`Then` 是 sequential feeding，後一步看得到前一步已提交的值。平坦規則不可混用兩者，也不支援巢狀 Then／Else。

<!-- conlang-test: then-rule -->
```lang
sign TutorialRule:
    syn:
        feature:
            status = enum(ready)
            checked = enum(no, yes)
            checked = no
            status => ready
                then checked => yes / $self.syn.status == ready
```

identity 轉換仍算 Matched，因此會阻擋 Else。未知 trait、畸形 path、`unify` 衝突等是 Error，不可偷走 fallback；Unmatched 才會試下一個 Else。`RuleRecord` 保存 RuleId、stage、dimension、branch、source line、`$self`／`$slot` reads 與 package provenance。

V3 expression 另有 `case:` 與 `when:`。`case:` 只取第一個 Matched fragment，fallback
拼作 `base:`；`when:`
則累加所有 Matched fragment。要注意 `when` 不是 sequential feeding：它先凍結合併前的
Sign，所有 guard 都只讀這份 snapshot，之後才把命中的匿名 fragment 按來源序合併。
因此前一支新增的 feature 不會使後一支 guard 改為 Matched。`when` 可位於 Sign、
`syn:`、`sem:`、`prag:` context；phon／feature scalar／role scalar 的選擇仍使用 `case:`。
`when` 的 fallback 仍拼作 `else:`。兩者的 fallback 都必須放最後；只有 `case` 的
`base:` 可以留白，表示沿用目前 context 的基底。

多個 branch 都檢查同一組 feature 時，可在 `case [dim.feature, ...]:` 先宣告欄位，
列中只寫值。`_` 不檢查該欄；其他欄位全部以 AND 匹配，仍依來源序 first-match：

<!-- conlang-test: bundle-match -->
```lang
sign TutorialCopulaChoice:
    syn:
        feature:
            tense = enum(present, past)
            person = enum(first, second, third)
            number = enum(singular, plural)
            form = enum(am, is, are, be)
            form = be
            form =
                case [syn.tense, syn.person, syn.number]:
                    [present, first, singular]: am
                    [present, third, singular]: is
                    [present, _, _]: are
                    base:
    phon:
        /be/
```

欄位須為 effective Sign 已宣告的 typed feature；欄數不符、未知欄位與 enum 值域外
的值都會報錯。必要 feature 已宣告卻缺值時是 P75 Error；optional feature 缺值或多候選尚未定案時不匹配常量。`_` 完全不讀該欄，即使該必要欄位缺值也不因此報錯。
完整範例見 [case／when 規範](../docs/specifications/case_when與context_fragment_v2.md)。

<a id="section-7"></a>
## 7. SignApplication 與 Paradigm

完整操作課程見 [Paradigm 與 SignApplication 專題](Paradigm與SignApplication教學.md)，
包含帶參數成員、partial 續填、失敗案例與可執行命令。本節保留基礎語法及完整 BE 來源。

<a id="section-7-1"></a>
### 7.1 Sign 是可 partial apply 的函式值

每個 Sign 都可用 `name(...)` 引用，slot 就是它的參數。應用不複製 stored Sign，也不
產生新的 SignId：

```lang
atom()                              /* 沒有必填 slot：回傳 atom 自身 */
wrapper()                           /* 尚缺必填 value：回傳 partial wrapper */
wrapper(value: {$slot.item})        /* 具名綁定，推薦寫法 */
wrapper({$slot.item})               /* 只有一個參數時的位置 shorthand */
outer(value: wrapper(value: $self)) /* 參數可以是 $self、slot 或巢狀 application */
```

多參數一律具名；參數名必須對應 callable 的 residual slot。partial value 可繼續傳遞或由
Rust `apply_arguments` 續填，但需要完整 Sign 的 consumer 會拒絕尚有必填 residual slot
的結果。這使「引用同一個 Sign」和「以某組 filler 具體化該 Sign」保持同一身分鏈。

<a id="section-7-2"></a>
### 7.2 Paradigm：依 bundle 選一個真正的 Sign

Paradigm 是水平連結，不是 Sign 的別名。它有自己的 ParadigmId，但執行結果保留被選
成員的 SignId。分支必須是顯式 `name(...)`，最後一定要有非空 `base`：

<!-- conlang-test: paradigm-deferred-autofill -->
```lang
Symbol a
Symbol b
Symbol c
Symbol e
Symbol i
Symbol j
Symbol m
Symbol r
Symbol s
Symbol t
Symbol u
Class vowel {a, e, i, u}

marker trait TutorialCopula:

paradigm TutorialBE:
    case [syn.tense, syn.person, syn.number]:
        [present, first, singular]: am()
        [present, third, singular]: is()
        [present, _, _]: are()
        base: be()

sign am:
    belongs TutorialCopula
    syn:
        feature:
            tense = enum(present, past)
            tense = present
            person = enum(first, second, third)
            person = first
            number = enum(singular, plural)
            number = singular
    phon:
        /am/

sign are:
    belongs TutorialCopula
    syn:
        feature:
            tense = enum(present, past)
            tense = present
            person = enum(first, second, third)
            person = first | second | third
            number = enum(singular, plural)
            number = singular | plural
    phon:
        /are/

sign be:
    belongs TutorialCopula
    syn:
        feature:
            tense = enum(present, past)
            tense = present | past
            person = enum(first, second, third)
            person = first | second | third
            number = enum(singular, plural)
            number = singular | plural
    phon:
        /be/

sign is:
    belongs TutorialCopula
    syn:
        feature:
            tense = enum(present, past)
            tense = present
            person = enum(first, second, third)
            person = third
            number = enum(singular, plural)
            number = singular
    phon:
        /is/

sign TutorialThirdSubject:
    syn:
        feature:
            person = enum(first, second, third)
            person = third
            number = enum(singular, plural)
            number = singular
    phon:
        /subject/

sign TutorialCopularClause:
    syn:
        slots:
            subject [*]
            copula [TutorialCopula]
        map copula autofill TutorialBE()
        feature:
            tense = enum(present, past)
            tense = present
            person = enum(first, second, third)
            person => $slot.subject.syn.person
            number = enum(singular, plural)
            number => $slot.subject.syn.number
    phon:
        /{$slot.subject} {$slot.copula}/
```

`autofill TutorialBE()` 會等 consumer 從 `subject` 算完 person／number，再用同一份 frozen
bundle 選 `is()`；所以結果是 `subject is`。若明確提供 `copula` slot，顯式 filler 會覆蓋
autofill。各成員若有相同 slot 介面，`TutorialBE()` 也可先回傳 partial member，再由
外層以 `TutorialBE(value: {$slot.value})` 轉送參數。

完整本體、錯誤契約、Rust／Query 消費者與 `.chg` 欄位見
[Paradigm 與 SignApplication V3](../docs/specifications/Paradigm與SignApplication_V3.md)。

<a id="section-8"></a>
## 8. 一個 deep sign，多個 surface realization

`phon:` 的 `/.../` 是 deep/default template；`realization:` 依 finalized token 第一匹配選 phon 分支；分支可含模板與音段規則，省略模板時沿用 deep template。選定後展開 `{$slot.NAME}`，確認只剩純 phon 字串，才交給 Tshiatūn 音變。詞界由 phon phrase 保存，`surface_phrase` 最後映射成空格；surface 永不寫回 sign。

使用此片段前，請在檔案開頭的 inventory 區補上 `Symbol s`（與 §1 的 Symbol 並列，
不能插在 trait／sign 定義之後），才能輸出複數字尾。

<!-- conlang-test: template-realization -->
```lang
sign TutorialNP:
    belongs TutorialNominal
    syn:
        slots:
            stem [TutorialNominal]
    phon:
        /{$slot.stem}/
        realization:
            case:
                $self.syn.number == plural:
                    /{$slot.stem}s/
                base:
                    /{$slot.stem}/
```

上面的模板替換仍是目前支援的表面，並非 realization 的終局職責。新撰寫的可派生
屈折應優先用[realization 音段規則](lang進階撰寫教學.md#realization-rules)；
補充形成員由 Paradigm 選擇，槽排列由 Sign 深層模板承擔。`she`／`her` 與語序
案例仍有庫遷移待辦，不能由模板範例推定所有遷移已完成。

Rust 端以 `DerivationContext::new().feature(Dim::Syn, "number", "plural")` 約束同一個 `TutorialNP` deep SignId。這是 occurrence constraint，不是 priority override；與固定值或規則結果衝突時在 phon 前失敗。

<a id="section-9"></a>
## 綜合案例：plural NP → clause

這是供已讀過相關分篇概念後查詢的 **綜合語法參考**，不承擔第一次成功執行的任務。
它使用人造語言與固定範例來源，不等於讀者的自訂 `.lang` 可以透過正式 CLI 推導。
既有測試會抽取、parse、
compile、先 derive plural NP，再把該 derived token 放入 clause，由 outer `slot_features`
注入 nominative 並從 deep baseline 重跑。結果同時檢查 surface、四維 token、recursive
roles、occurrence trace 與兩次執行決定性。

<!-- conlang-test: tutorial-complete -->
```lang
Symbol d
Symbol o
Symbol g
Symbol r
Symbol u
Symbol n
Symbol s
Class vowel {o, u}

trait TutorialEntity:
    belongs Semantic

trait TutorialNominal:
    belongs TutorialEntity
    syn:
        feature:
            number = enum(singular, plural)
            case = enum(nominative, accusative)?

trait TutorialPredicate:
    belongs Semantic

trait TutorialClauseFrame:
    sem:
        roles:
            agent [TutorialEntity]
            predicate [TutorialPredicate]

sign dog:
    belongs TutorialNominal
    phon:
        /dog/

sign run:
    belongs TutorialPredicate
    phon:
        /run/

sign TutorialNP:
    belongs TutorialNominal
    syn:
        slots:
            stem [TutorialNominal]
    sem:
        feature:
            interpreted_case = enum(nominative, accusative)?
            interpreted_case => $self.syn.case
        roles:
            referent [TutorialEntity]
            referent = {$slot.stem}
    prag:
        feature:
            discourse_case = enum(nominative, accusative)
            discourse_case => $self.sem.interpreted_case
    phon:
        /{$slot.stem}/
        realization:
            case:
                $self.syn.number == plural:
                    /{$slot.stem}s/
                base:
                    /{$slot.stem}/

sign TutorialClause:
    belongs TutorialClauseFrame
    syn:
        slots:
            subject [TutorialNominal]
            predicate [TutorialPredicate]
        slot_features:
            subject.case = nominative
    sem:
        roles:
            agent = {$slot.subject}
            predicate = {$slot.predicate}
    phon:
        /{$slot.subject} {$slot.predicate}/
```

<a id="section-10"></a>
## 10. library、export 與 caller override

`compile_system` 自動載入 enabled std；`compile_with_libraries` 明選一個 natural package 與 embedded plugins。v2 專案則先解析 `project.toml`，將同一份 `ResolvedPackages` 傳給 `compile_document_with_packages`。`std/cxg` 提供 form–meaning schema、slots 與 rules；Grambank 保存 `0/1/?` 類型觀察；`natural:en-standard` 提供具體 English signs 與 Paradigms。

套件中的 trait、paradigm、sign 必須在宣告最前面加 `export`，外部才能直接引用或覆寫，例如 `export trait Noun:`。schema 2 的 `exports.tsv` 是選用的穩定 ID 表，不能替沒有 `export` 的定義開放權限。套件內部仍能使用自己的私有定義。

以 [English 套件教學](package-exports/README.md)的最小套件為例，專案可在 `[packages.aliases]` 設定 `English = "natural:english"`，然後以 `English.Noun`、`English.cat()` 引用其公開定義。同名匯出無法唯一解析時，裸名會報錯。在本地宣告 `trait English.Noun:` 會整個替換此專案使用的公開定義，未寫出的舊內容不會自動保留；原套件檔案不會被修改。

rule ID 繼續使用套件 namespace。`language()` 保存 caller source，`effective_language()` 則是供 runtime 使用、已解析作用域的完整語法，包含公開定義所需的私有實作。

<a id="section-11"></a>
## 11. 用自己的來源推導

將 §9 的完整來源存成自己的 complete.lang，從 repository 根目錄執行：

```sh
cargo run -p conlang-cli -- preview complete.lang --sign TutorialNP --slot stem=dog --context syn.number=plural --trace
```

修改來源中 NP 的 realization，再執行相同命令比較表層與角色。不要把固定 Rust 範例的輸出當成你這份檔案的結果。
若要嵌套詞組，依 [autofill](lang-course/17-autofill.md) 在來源中保存 application，然後預覽消費者。

<a id="section-12"></a>
## 12. diagnostics、Semantic JSON 與 `.lang`／`.chg` 邊界

`.lang` 保存可編譯的共時來源；`<name>.lang.ids.json` v2 保存 stable NodeId。`.chg` 只對 caller `LanguageDocument` 執行 Insert／Delete／Update／Move，不改 effective libraries、CompiledSystem、DerivedToken 或 surface。ChangeSet resolve 後 selector 固化為 `node(kind,@namespace:ordinal)`，每個 statement 原子 commit；compile 是 dirty revision 的 lazy cache。

常見診斷：`FEATURE_UNDECLARED`、`FEATURE_VALUE_OUT_OF_DOMAIN`、`SLOT_FEATURE_DUPLICATE_TARGET`、`SLOT_FEATURE_DOMAIN_MISMATCH`、`ROLE_REQUIRED_MISSING`、`DERIVATION_FEATURE_CONFLICT`、`IDENTITY_SOURCE_MISMATCH`、`CHANGESET_BASE_SOURCE_MISMATCH`。

**操作邊界：**完整推導使用 preview --sign；選擇與剩餘參數使用 --paradigm 或 --inspect。後兩者明確不輸出最終音形。

固定執行順序：evaluate fillers → frozen probe → atomic occurrence constraints → filler Syn/Sem/Prag re-evaluation → filler realization → compose deep outer token → outer context → outer Syn/Sem/Prag → pure phon realization → Tshiatūn → surface。

<a id="appendix-a"></a>
## 附錄 A：canonical grammar 導覽

| 層次 | canonical 寫法 | 用途 |
|---|---|---|
| inventory | `Symbol`、`Class`、`Prosody`／distribution declaration | 建立純 phon inventory 與環境 |
| ontology | `trait`、`marker trait`、`global trait`、`belongs` | 分類、繼承與 frame identity |
| lexical/construction sign | `sign NAME:` | 同一 deep form–meaning pairing |
| 四維 block | `phon:`、`syn:`、`sem:`、`prag:` | 維度隔離的 Def、Rule 與契約 |
| typed feature | `feature: NAME = enum(...)`／`NAME = VALUE`／`NAME => EXPR` | 有限 domain、值與求值規則 |
| valence | `slots:`、`NAME [Trait]?`、`NAME [*]` | required／optional filler contract |
| occurrence forwarding | `slot_features: SLOT.FEATURE = RHS` | 將 governor constraint 給單次 filler occurrence |
| semantic arguments | `roles: NAME [Trait]?`／`NAME = {$slot.NAME}` | typed recursive Sem |
| deep phon | `/.../` | default 完整 phon template與詞界 |
| conditional surface | `realization: case:`／`base:` | 由 finalized token 選 phon 模板與規則 |
| rule control | `RULE`、縮排 `then` 或 `else` | sequential feeding 或 first-match fallback |
| metadata | `origin`、`provenance`、`lifecycle`、`entrenchment`、`lexicalized` | 共時來源資訊；不屬四維動力學 |

<a id="appendix-b"></a>
## 附錄 B：可編輯 Node 與不入 `.lang` 的資料

stable identity sidecar 為 Language root、inventory／distribution entry、Trait、Paradigm、Sign、Block、所有 SignItem、Case／CaseBranch／Application、Rule／Then／Else branch 與 realization branch 保存 `NodeId`。`ParadigmId`、`SignId`、`RuleId` 是 typed wrapper；rename 保 ID，Move 保整棵子樹 ID，Delete＋Insert 必換 ID。

`.lang` 不保存一次使用事件的 DerivationContext、FillerSnapshot、DerivedToken、OccurrenceRecord、surface、attestation、ChangeSet、History State、prompt/model/provider。Semantic JSON 是可驗證的 detached DTO；`.chg` 是 caller source edit；兩者都不是 `.lang` 新關鍵字。
