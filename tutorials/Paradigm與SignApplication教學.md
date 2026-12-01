# Paradigm、SignApplication 與新語法教學

[返回教學目錄](README.md) · [分篇 Paradigm 入門](lang-course/14-paradigm.md) · [共時參考](共時lang語法教學_v1.md) · [進階撰寫](lang進階撰寫教學.md)

本篇是 Paradigm／SignApplication 的**深入參考**，一頁收集多個相關契約；第一次學習
請依序閱讀獨立的[Paradigm](lang-course/14-paradigm.md)、
[bundle](lang-course/15-bundle.md)、[SignApplication](lang-course/16-sign-application.md)、
[autofill](lang-course/17-autofill.md)與[partial](lang-course/19-partial.md)。下文完整來源可另存為自己的檔案，用[來源預覽](引擎預覽與修改比較.md)直接選擇成員、填槽及觀察剩餘參數。

## 目錄

- [1. trait、Sign、Paradigm 各負責什麼](#three-kinds)
- [2. 依 bundle 選成員與 deferred autofill](#autofill)
- [3. 帶參數的 Paradigm 與 Sign body case](#parameterized-members)
- [4. partial application：先選，再填參數](#partial)
- [5. 失敗條件、優先順序與身分](#errors)
- [6. 從舊 realization 寫法遷移](#migration)
- [7. 其他新內容的學習入口](#new-syntax)
- [8. 執行與驗證](#run)

<a id="three-kinds"></a>
## 1. trait、Sign、Paradigm 各負責什麼

| 本體 | 回答的問題 | 寫法 | 身分 |
|---|---|---|---|
| trait | 是什麼類別、共用什麼契約？ | `belongs Nominal`、`Agreement<Nominal>` | 分類與模板，不是 callable Sign |
| Sign | 如何把形式、意義與參數組合成一個值？ | `sign Clause:`、`Clause(subject: dog())` | 保持 SignId；slot 是參數 |
| Paradigm | 在這組特徵下使用哪個既有 Sign？ | `paradigm BE:`、`BE()` | 關係有 ParadigmId，結果使用所選成員的 SignId |

`belongs BE` 不能代替 `BE()`；`Nominal()` 也不能把 trait 當成詞。
Paradigm 不會建立匿名替代詞，不會把每個候選的 phon 混在一起。
帶型別參數的 trait 與帶 slot 參數的 Sign／Paradigm 是不同機制。

<a id="autofill"></a>
## 2. 依 bundle 選成員與 deferred autofill

先使用[主教學 §7.2 的完整 BE 來源](共時lang語法教學_v1.md#section-7-2)。
其中 am／is／are／be 都是 stored Sign，以下是該完整來源的選擇部分：

```lang
paradigm TutorialBE:
    case [syn.tense, syn.person, syn.number]:
        [present, first, singular]: am()
        [present, third, singular]: is()
        [present, _, _]: are()
        base: be()
```

這個區塊須搭配完整來源的成員宣告，不能單獨編譯。欄位有順序；一列中所有
非 `_` 欄位都必須命中。`_` 不讀該欄位。從上往下取第一個命中列，最後非空
`base` 是 fallback，不能寫成空白 `base:` 或 `else:`。

| bundle | 所選 Sign |
|---|---|
| present／first／singular | am |
| present／third／singular | is |
| present／third／plural | are |
| past／third／singular | be（此教學的 fallback，不是完整英語過去式模型） |

`map copula autofill TutorialBE()` 的工作順序是：先放明示的 subject filler，
由 consumer 的 feature 規則算出 person／number，再凍結 bundle，最後選 copula。
因此不是在看到 `map` 那一行時就先選 be。完整範例得到 `subject is`。

用 Rust 明示 `SlotFiller::sign("copula", "be")` 時，該 filler 優先於 autofill，
結果為 `subject be`。
這示範預設填槽的優先序，不是在建議這句英語的用法。
多個 deferred autofill 共用同一份 consumer probe，全部成功才提交；不是逐槽
把前一次選擇餵入下一次選擇。

<a id="parameterized-members"></a>
## 3. 帶參數的 Paradigm 與 Sign body case

Paradigm 的成員也可以是構式。下面是一份可獨立載入的完整來源：兩個成員都留下
`value` slot；FORM 決定選哪一個，chooser 把自己的 filler 傳給所選成員。
`left_form`／`right_form` 示範選不同構式，不是自然語言分析。

<!-- conlang-test: paradigm-parameterized -->
```lang
Symbol l
Symbol r
Symbol a
Class vowel {a}

marker trait TutorialValue:

paradigm FORM:
    case [syn.variant]:
        [left]: left_form()
        base: right_form()

sign atom:
    belongs TutorialValue
    phon:
        /a/

sign left_form:
    syn:
        slots:
            value [TutorialValue]
        feature:
            variant = enum(left, right)
            variant = left
    phon:
        /l{$slot.value}/

sign right_form:
    syn:
        slots:
            value [TutorialValue]
        feature:
            variant = enum(left, right)
            variant = right
    phon:
        /r{$slot.value}/

sign chooser:
    syn:
        slots:
            value [TutorialValue]
        feature:
            variant = enum(left, right)
    phon:
        /{$slot.value}/
    case [syn.variant]:
        [left]: FORM(value: {$slot.value})
        base: FORM(value: {$slot.value})

sign output:
    syn:
        slots:
            item [*]
    phon:
        /{$slot.item}/
```

對 chooser 傳入 `value = atom`，並用 DerivationContext 指定 variant：left 得 la，
right 得 ra。這裡的 Sign body `case` 回傳完整 application，所以結果使用
left_form／right_form 的 SignId；如果回傳的是匿名 Sign fragment，則保留原 SignId。

`FORM(value: {$slot.value})` 先選成員，再把具名參數送到該成員的 residual slot。
各成員的 match-feature domain 必須相同，預先綁參數後剩餘的 slot 介面也必須相同。
多參數呼叫一律用 `name: value`；單參數才可以用位置 shorthand。
巢狀 application 可作引數，例如 `Outer(value: Inner(value: {$slot.item}))`；
這是呼叫形狀示意，需有對應的 Outer／Inner 宣告。

<a id="partial"></a>
## 4. partial application：先選，再填參數

將上一節完整來源存成自己的 forms.lang：

```sh
cargo run -p conlang-cli -- preview forms.lang --paradigm FORM --context syn.variant=left --trace
cargo run -p conlang-cli -- preview forms.lang --paradigm FORM --context syn.variant=left --slot value=atom
cargo run -p conlang-cli -- preview forms.lang --sign chooser --slot value=atom --context syn.variant=left
```

前兩條分別顯示 left_form 尚缺 value、填入後已飽和；第三條才執行完整推導並得到 la。將 left 換成 right，觀察成員身分與 ra。改寫自己的 left_form 音形再執行，結果必須隨來源變動。

這與 `map slot autofill FORM()` 有一個關鍵差異：autofill 的 consumer 需要可用的
filler，若所選成員仍有 required residual slot，不能默默留空或回頭換 base。
要在 `.lang` 轉送參數，就像 §3 明寫 `FORM(value: {$slot.value})`。

<a id="errors"></a>
## 5. 失敗條件、優先順序與身分

| 問題 | 結果／修正 |
|---|---|
| 缺少或留空 Paradigm base | parse 拒絕；最後寫 `base: member()` |
| 成員不存在 | `PARADIGM_UNKNOWN_MEMBER_SIGN` |
| 成員剩餘 slot 介面不同 | `PARADIGM_MEMBER_SIGNATURE_MISMATCH`；統一參數介面 |
| 分支模式與成員固定值衝突 | `PARADIGM_MEMBER_PATTERN_CONFLICT` |
| 必要 feature 缺值 | P75 Error，不能靠 base 躲過；`_` 不讀欄位 |
| optional 缺值或候選尚未定案 | 不匹配單一常量，可能走後續列／base |
| 已選成員的參數或執行失敗 | 直接回報，不回溯挑下一列 |
| 以另一 Paradigm 直接作成員 | 不符合「成員為 Sign application」契約 |

來源順序是 first-match，不是 best-match、機率抽樣或 package priority 決勝。
將廣泛的 `_` 列放前面可能遮蔽後列；不要期待系統自動挑更具體的一列。
Paradigm 的成員選擇 trace 會記錄關係與成員身分；它不是把 phon 字串換掉而已。
sidecar、export 與 Query catalog 都有獨立的 Paradigm 身分，lexicon 則列 Sign。

<a id="migration"></a>
## 6. 從舊 realization 寫法遷移

| 想做的事 | 現行分工 |
|---|---|
| 多個成員共用分類、feature domain、slots | trait |
| be／am／is／are 之間選一個既有成員 | Paradigm + 獨立 Sign |
| 把選中的 copula 放到子句 | consumer slot + deferred autofill |
| 決定主語、動詞等槽的排列 | Sign 的深層 phon template |
| 可派生的加綴、ablaut 等音段變化 | realization 規則 |
| 依條件合併同一 Sign 的資料片段 | case／when fragment |

遷移順序：先建立獨立成員與共同契約，再建立 Paradigm，讓 consumer 明列 slot
及選擇 bundle，最後把硬編在 phon 模板裡的成員字串改為 slot 插值。
不要直接刪掉舊模板而沒有補好 consumer 與成員。

BE／DO 的庫 consumer 已使用 Paradigm；she／her 與部分語序仍有遷移待辦。
realization 分支的模板替換已被 I40 禁止；英文庫遷移完成前只報
`REALIZATION_TEMPLATE_FORBIDDEN` Warning，新寫的成員替換應交給 Paradigm。
逐 slot 的不同選擇 context 也不能從 consumer-wide bundle 自動推導。

<a id="new-syntax"></a>
## 7. 其他新內容的學習入口

| 新內容 | 教學 |
|---|---|
| 參數化 trait、bound、marker／global | [主教學 §5](共時lang語法教學_v1.md#section-5) |
| bundle case、必要 feature 的 `?` 規則 | [分支與缺值](lang進階撰寫教學.md#branches) |
| Sign body case、callable、partial | 本篇 §3–4 |
| when frozen matching、Syn／Sem／Prag fragment | [when 完整範例與目前路徑限制](lang進階撰寫教學.md#branches) |
| feature `=` + case 與 `=>` 規則的分工 | [分支速查](lang進階撰寫教學.md#branches) |
| 候選聯集與 occurrence 求交 | [未定案值域](lang進階撰寫教學.md#values) |
| equal／before／adjacent constraints | [約束教學](lang進階撰寫教學.md#constraints) |
| realization 規則與 deep template 分工 | [實現規則](lang進階撰寫教學.md#realization-rules) |

<a id="run"></a>
## 8. 從自己的檔案驗證

執行 §4 的 CLI 操作即可修改來源、切換 context、觀察選中身分及剩餘參數。
[分篇課程](README.md#course)依序拆解 Paradigm、bundle、SignApplication、autofill 與 partial，每篇只引入一個概念。
