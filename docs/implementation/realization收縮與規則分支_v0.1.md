# realization 收縮與規則分支 v0.1

> **狀態:語法核心已定；補充形缺口已由 V3 結清(2026-09-06)。** 本檔 §2 的四條決策
> **擬編 P93–P96**，待擁有者確認編號後回填《架構修補彙整》。§5 保留原問題脈絡，
> 現行裁定以 `Paradigm與SignApplication_V3.md` 為準。
>
> **2026-12-01 擁有者裁定**:(1) **I39** Sign 自帶的 `phon:` 規則改為循環套用,見 §2.1;
> (2) **I40** realization 分支禁止 `/…/` 模板,見 §3 B4。教學語料已遷移(D7);
> 英文庫遷移(D1–D3、D5)完成前,B4 暫以 Warning 落地。決策正文登記於
> [實作決策 §9](05_M0實作參照_v1.0.md)。
>
> 上游依賴:Tshiatūn `3105363`(插入語法 `* => er / _ #`、方向敏感邊界、1→N 擴張)。

---

## 1. 定調:哪個 part 承擔什麼

這是本檔的根。所有決策都是它的推論。

| part | 承擔 |
|---|---|
| **sign** | 語法範疇(`belongs` + syn feature)、**儲存的形** |
| **構式** | 槽的排列(深層模板)、範疇的**計算**(`=>` 規則) |
| **realization** | **音段變換**,條件寫在範疇上 |

**終局是 realization 只剩規則。** V3 已把補充形移成 Paradigm 選擇的 stored Sign；
2026-12-01 起分支模板屬禁止形(§3 B4)。尚未遷移的語序與詞位內 allomorph 案例
在遷移期仍可求值,但會收到 `REALIZATION_TEMPLATE_FORBIDDEN` Warning。
Sign 不受任何範疇條件控制的局部規則,直接寫在自己的 `phon:` 底下(§2.1)。

**2026-09-12 擁有者補裁**：`she`／`her` 這類詞位內替換也移交 Paradigm，
由獨立 Sign 承擔成員身分；不再以同一 Sign 的 realization 模板替換作終局。
這是預期行為的裁定，當前英文庫尚未遷移。可派生的音段變換仍屬 realization 規則。

### 1.1 為什麼不是新增 `block` 機制

先前提案是在 realization 內新增位置類 `block`(Stump 的 PFM rule block)。**否決**:
引擎已有兩套位置機制——構式的 `syn: slots:`(句)與 `word::derive` 的 `Component::Ring`(詞)
——而詞綴本來就是 sign(`sign suffix_ap:`),`Stage` 的 stem/word/phrase 是**規則套用階段**
而非範疇分界。**詞句平等已是既成事實**,再加第三套位置機制等於重蹈 P86/P88 收掉的重複。

**位置類 = 構式 slot。** 納瓦霍動詞 11 個前綴位 = 一個有 11 個槽的構式,與及物構式有
agent/patient 兩個槽是同一件事。PFM 反對「詞素是獨立詞項」的那些論證(累積實現、延展實現、
零實現、非串接)在構式模型裡不適用——slot 是**構式內部的角色**,不是獨立詞項。

### 1.2 語料證據

以下是 V3 遷移前對 `en-standard/grammar.lang` 八條 realization 的全數盤點；當時**沒有一條**在做音韻條件化的同位異形；
七條在做「這個槽該填什麼」,只是沒有語法可寫,只好整份模板複寫:

| 行 | sign | 分支實際改了什麼 |
|---|---|---|
| 212 | `she` | 整詞換 `/she/` → `/her/` |
| 374 | `EnglishCountNounForm` | 給 stem 加 `s` |
| 441 | `EnglishSVIntransitive` | 給 predicate 加 `s` |
| 473 | `EnglishSVOTransitive` | 給 predicate 加 `s` |
| 496 | `EnglishCopularPredication` | **`{$slot.copula}` → 字面 `is`** |
| 523 | `EnglishDoNegation` | **`{$slot.auxiliary}` → 字面 `does`** |
| 547 | `EnglishPolarQuestion` | **`{$slot.auxiliary}` → 字面 `does`** |
| 570 | `EnglishPeriphrasticPassive` | **`{$slot.auxiliary}` → 字面 `is`** |

三個硬證據:

1. **同一詞彙事實寫了兩遍**:`is` 硬編在 496 和 570,`does` 硬編在 523 和 547。
2. **詞位存在,屈折形不存在**:`sign be:` / `sign do:` 是 sign,`is` / `does` 是模板裡的字串常量。
3. **硬編是被 `+s` 逼出來的**:`{$slot.X}s` 對 `walk` 可行,對 `be`/`do` 產出 `*bes`/`*dos`,
   所以到 copula 和 auxiliary 就退回硬編。

**根因**:名詞有屈折構式(`EnglishCountNounForm` 有 `stem [Noun]` 槽),**動詞完全沒有**,
所以動詞形態只能做在小句構式上。

V3 後 #5–#8 已改由 `EnglishBE`／`EnglishDO` Paradigm 透過 deferred autofill 選取
獨立的 `is`／`does` stored Sign；上表只保留為問題發現紀錄。

---

## 2. 已定決策(擬 P93–P96)

### P93 分支 body = phon block body

realization 的 case 分支底下,寫的就是一個 `phon:` 區塊的 body:**一個深層模板 + 若干規則**。

```
phon:                              realization:
    /pa/                               case:
    p a => b a @stage stem                 <guard>:
                                               /{$slot.stem}er/
                                               a => ä
```

語意統一為 **分支 =(base, rules)**:base 預設為 sign 的深層模板,rules 預設空。
只有模板的分支 = `(模板, [])`,是新語意的特例。

> **2026-12-01 收縮**:分支 body 的模板部分已被 §3 B4 禁止,終局的分支只剩
> `(sign 深層模板, rules)`。下方表示統一與 fragment 結構仍有效:它們描述既有語料
> 與遷移期的解析,不是對模板分支的鼓勵。

**表示也統一:phon 模板一律存成 fragment,單行也是。** 曾讓單行 `/…/` 留在純量
`PhonTemplate` 以求 digest 不動,但那使同一件事有兩種節點結構——純量**不產生節點**
(`enumerate_expression_node` 的 `_ => {}`),fragment 的 items 各是節點。刪掉
`(模板, [規則])` 的規則時,重新解析的 canonical 塌陷成純量而 manifest 還記著
`Items(0)` → `ShapeMismatch`。統一表示換來編輯下的穩定。

**只統一模板。** `PhonInterpolation` / `Projection` 帶著結構化的 `SignApplication`
(遞迴套用另一個構式要用),壓成 phon 區塊的 Def 字串會讓那個結構消失;它們也沒有
「模板 + 規則」的形狀,不會遇到上述塌陷。

實測:**不需要 rebless**。canonical 文字逐位元未變,而 identity manifest 不進
library lock digest(lock 只涵蓋來源內容),`restore.chg` 原樣通過。

實作上**不新增 `Expression` variant**:`Expression::DimFragment { dim, items }` 已存在,
其排除 phon 的理由(「Phon uses its existing pure-template representation」)在本決策後失效,
解除排除即可。分支 body 的解析器直接復用 phon block body 的解析器,**零新文法**。

### P94 模板管語序,規則管音段變換

| | 職責 | 為何不可互換 |
|---|---|---|
| **模板** | 槽的**排列**——構式的形式極 | 規則不能重排槽(`EnglishPolarQuestion` 的倒裝) |
| **規則** | 對排好的形做**音段變換** | 模板寫不出 ablaut(`sing`→`sang`) |

上游 Tshiatūn `82764ce` 之後,加綴已可寫成插入規則(`* => er / _ #`),故**保留模板的理由
不再是「規則做不到加綴」,而是語序**。

### P95 多音段實現必須寫成單一 token

```
* => er  / _ #     ✅
* => e r / _ #     ❌ InvalidRewrite
```

這是**上游硬約束**,不是實作偏好。Lexurgy 在 `element/Sequence.kt:73` 對序列做硬性長度檢查,
長度不符丟 `InvalidTransformation`;空格分隔的 `e r` 是兩個 element,對上一個 `*` 必然拋錯。
`er` 與 `e r` **不等價、也不該等價**。

**conlang-engine 的產生器把模板降階成規則時,多音段一律輸出單一 token。**

### P96 詞界一律來自顯式陳述

**詞素邊界 `+` 由作者手寫在模板裡,引擎不推斷。**

```
/{$slot.nominal}+{$slot.marker}/     ← 兩個詞素
/{$slot.c1}a{$slot.c2}a{$slot.c3}a/  ← 三個槽,一個詞根(k-t-b),無縫
```

**已實測可用,零實作**:`+` 原樣通過 `template_references`(它只管 `{...}`)、進 `build_phrase`、
產生 Stem 括號,`@stage word` 規則在縫上命中。

否決自動發縫的兩案:

- **從空白推斷**——正是 P85 剛移除的「首段猜測」同一模式(從表面形式推斷結構)。
- **一律發縫**——對非串接形態**可證明地錯**:阿拉伯語詞根三槽一詞素,中綴使一個詞素被切成兩截。

詞素結構是**分析主張**,不是槽排列的函數。`word::derive` 自動發 `+` 不是因為它較聰明,
而是**那條路的結構本來就是顯式的**(`Component::Ring` 是呼叫端建的樹)。統一成一句話:

> **詞界一律來自顯式陳述,只是記法不同——一邊是樹,一邊是模板。**

### 2.1 附帶必須記載:循環 / 後循環分層

**目前無任何文件記載,不寫下一個人會把實現規則塞進 `@stage stem`。**

```rust
material.phon = if let Some(realized) = token.realized_phon_input() { ... }  // construction.rs:1753
```

外層構式拿到的是內層**實現後**的形。故:

| 層 | 何時跑 | 對象 |
|---|---|---|
| **Sign 局部 `phon:` 規則**(含繼承自非 global trait 者) | 逐層,模板展開(槽已填入內層實現形)之後 | 該 Sign 的產物 |
| **realization 分支規則** | 逐層,緊接局部規則之後 | 該 Sign 的產物 |
| **global trait 的 `@stage` 一般音變** | Tshiatūn 最後一趟 | 整個 phrase |

前兩者**循環**(cyclic),後者**後循環**(post-cyclic)。這是 Lexical Phonology 的標準分層。
`{$slot.X}s` 的 /s/~/z/~/əz/ 同位異形歸後循環,架構上乾淨。

每層的順序是:**模板展開 → Sign 局部規則 → 命中分支的規則**。兩種循環規則都只含
DSL 域宣告與該 Sign 的規則,不含全域規則;同一套順序在根節點、derived token filler
與 stored filler 三條路徑一致(`system/phon.rs` 的 `realize_phon`、`construction.rs`
的 filler realization)。

**2026-12-01 擁有者裁定**:此前 Sign 局部規則只在該 Sign 是推導根節點時接在全域規則
之後、對整個 phrase 跑一次;作為填入值時從未被收集,也沒有診斷——靜默丟失,迫使
作者以單值假特徵加 realization case 來讓無條件規則生效。裁定改為上表的循環套用,
並接受根節點的次序變更(由「全域之後、整個 phrase」改為「全域之前、只作用於該 Sign
的產物」)。登記為 **I39**;測試與迴歸見
[驗證紀錄](../verification/realization-cyclic-local_2026-12-01.md)。

---

## 3. 變更清單

### A. 語言核心

| # | 檔案 | 內容 |
|---|---|---|
| A1 | `lib.rs` | `Expression::DimFragment` 解除 phon 排除 |
| A2 | `parser.rs:327` | `is_fragment_context` 納入 `PhonContext`,復用 phon block body 解析器 |
| A3 | `system.rs:1722` | `PhonContext` 型檢接受 fragment 形式 |
| A4 | `system.rs:4356` `realize_phon` | 分支命中後以 base 展開,再跑分支帶的規則 |
| A5 | `printer.rs` | 印分支內的模板 + 規則 |
| A6 | `construction.rs` | **不動**——手寫 `+` 原樣通過(P96) |

### B. 診斷

| # | 碼 | 條件 | 級別 |
|---|---|---|---|
| B1 | `TEMPLATE_ADJACENT_SLOTS_FUSED` | 相鄰 `{$slot.X}{$slot.Y}` 無分隔 | Warning(融合對非串接形態合法) |
| B2 | `REALIZATION_RULE_WITHOUT_BASE` | 分支帶規則但 sign 沒有深層模板(B4 後分支本身不再提供 base) | Error |
| B3 | `REALIZATION_RULES_INERT` | 分支帶規則卻對展開形無作用 | `CaseRecord.diagnostic_code`(執行期) |
| B4 | `REALIZATION_TEMPLATE_FORBIDDEN` | 分支(含巢狀 case)回傳 `/…/` 模板,不論是否帶規則 | I40 裁定為禁止;英文庫 D1–D3、D5 遷移完成前暫為 Warning,模板照舊求值 |

### C. changeset / `.chg`

| # | 位置 | 內容 | 結果 |
|---|---|---|---|
| C1 | 定址 | branch → rule | **免費**:`enumerate_expression_node` 早已把 `SignFragment \| DimFragment` 的 items 當分支的直接子節點 |
| C2 | 原語編輯 | 插入/更新/刪除分支內規則 | update/insert **可用**;delete 見 §5 缺陷 |
| C3 | `identity.rs` | 分支內規則進內容雜湊 | **免費**,同 C1 |
| C4 | `restore.chg` | 語料改動後 rebless | 本輪語料未動,**不需要**;若採 §5(a) 則需要 |

C1/C3 免費得到,是 P93「不新增 `Expression` variant、改用既有 `DimFragment`」的直接回報。

### D. 語料遷移

| # | 對象 | 改成 | 狀態 |
|---|---|---|---|
| D1 | **新增** `EnglishFiniteVerbForm` | 吃 `stem [Verb]`,規則分支處理**可派生**屈折 | 可做 |
| D2 | #3 / #4 小句構式 | 去掉 `{$slot.predicate}s`,predicate 改填 D1 的產物 | 可做 |
| D3 | #2 `EnglishCountNounForm` | 規則分支處理 `mouse`→`mice` | 可做 |
| D4 | `EnglishPluralNP`、std:cxg 的 `PrefixNegation` / `SuffixNegation` | 三處相鄰槽補 `+` | 可做;三處皆為真缺陷,但 **B1 只抓到第一處**(見 §5 覆蓋缺口) |
| D5 | #1 `she`/`her` | **2026-09-12 補裁：移為獨立 Sign，由 Paradigm 選擇**；取代先前「不動」安排 | 待遷移 |
| D6 | #5–#8 硬編 `is`/`does` | `EnglishBE`／`EnglishDO` 選 stored Sign | **V3 已完成** |
| D7 | 教學與測試語料的模板分支:`tutorials/sem-prag-encoding/encoding.lang` 的 `Give`(`pa-` 前綴)、`tutorials/partial-value-calls/past.lang` 的 `DefaultPast`(`SING` 分支以模板去掉 `ed`)、`crates/language/tests/fixtures/tutorial_complete.lang` 的 `TutorialNP`(`{$slot.stem}s`) | 改為規則分支:`Give` respectful 分支 `* => pa / # _`;`DefaultPast` 深層模板改 `/{$slot.stem}/`,base 分支 `* => ed / _ #`、`SING` 分支只留 `i => a`;`TutorialNP` plural 分支 `* => s / _ #`。表層不變(`paagibo`、`walked`／`sang`、`dogs`) | **2026-12-01 完成** |

2026-12-01 D7 遷移後,B4 Warning 只出現在英文庫:`she`(D5)、`EnglishCountNounForm`(D3)、
`EnglishIntransitiveClause`／`EnglishSVOTransitiveClause`(D1/D2)。這四處遷移後,B4 才能升為 Error。
`sem_roles_self_phon_realization_v1.md` 以這些英文庫 Sign 為例的段落已標為遷移期寫法。

**D6 的 V3 解法**不是把字串分支搬到另一個構式，而是讓 `is`／`does` 成為帶範疇的
獨立 Sign，由具名 Paradigm 在 frozen bundle 上 first-match，consumer 再用 deferred
autofill 取得它們。因此補充形的本體、選擇與槽填充分層保存。

### E. 文件

| # | 檔案 | 內容 |
|---|---|---|
| E1 | 本檔 | P93–P96 + 定調 + 循環分層 |
| E2 | `共時lang語法教學_v1.md:163` | realization 段改寫 |
| E3 | `chg_authoring_insert_update_v0.md:81,224` | realization 定址表 |

### F. 測試

| # | 內容 |
|---|---|
| F1 | 手寫詞界:有縫則 `@stage word` 命中、無縫則不命中(P96 迴歸守衛) |
| F2 | 分支帶規則的 parse / roundtrip / 求值 |
| F3 | 巢狀構式的循環順序(內層實現形餵外層) |
| F4 | B1–B3 正負例 |

---

## 4. 上游驗證紀錄(Tshiatūn `3105363`)

本設計依賴的上游能力,已在 worktree 實測:

| 探針 | 輸入 → 輸出 |
|---|---|
| `i => a / _ n g` | `sing` → `sang`(ablaut) |
| `* => er / _ #` | `sang` → `sanger`(純加綴) |
| `a => e / M _ n` 然後 `* => er / _ #` | `Mann` → `Menner`(**一分支兩規則,依序**) |
| 上者反序 | 同樣 `Menner` |

邊界方向(`_ #` vs `# _`)、插入後 morph 括號連續不重疊、`p => *` 與 `* => *` 舊語意——均未退化。

---

## 5. 決議紀錄與其餘待辦

> 本節是這些項目的**權威出處**。跨主題的總覽(含語料遷移、文件、測試等已定方向
> 的欠項)見 [`待辦清冊_P72-P96_v0.1.md`](待辦清冊_P72-P96_v0.1.md)。

### ✅ 補充形機制(填充者選擇；V3 已解)

**問題**:「be + 三單 = is」是詞位事實。按 §1 的定調,`is` 應是 sign:

```
sign is:
    belongs EnglishCopula
    syn:
        finite_form = third_singular
    phon:
        /is/
```

範疇在 sign 上、形在 sign 上,realization 不必決定任何事。但**選中它需要填充者選擇**,
而現在 `SlotFiller::sign(slot, name)` 由呼叫端指名。

**已知條件**:

- **構式軸的選擇已經存在**——`System::derive_candidates(category, fillers, mapping, context)`
  遍歷所有滿足該範疇的構式、逐一試填,不相容者**靜默跳過**而非報錯。
- **槽約束機制已經存在**——`syn: slot_features:`。
- 缺的是同一套邏輯搬到**填充者軸**。

| 選項 | 內容 | 結果 |
|---|---|---|
| **1** | 填充者選擇:補充形成為 sign,構式依槽約束比對選中 | **採用並具體化為 V3 Paradigm + deferred callable autofill** |
| **2** | 詞位儲存屈折形,構式讀取 | 需要 phon 值的 feature;是「word 延伸」模型的變形,已判定為病灶 |
| **3** | 不做,補充形留在構式分支當字串 | 已淘汰；en-standard 不再硬編 `is`／`does` |

D6(#5–#8) 的阻塞已解除。Paradigm 使用 bundle `case`、顯式 SignApplication 與必填
`base`；選中後保留成員 SignId，詳細契約見
[`Paradigm與SignApplication_V3.md`](../specifications/Paradigm與SignApplication_V3.md)。

補充形仍是 blocking 的詞彙層樣貌；可派生形態走規則／realization，補充形則由
Paradigm 明列的 stored Sign 承擔，兩者不再共用字串模板作為假詞彙層。

### ✅ 表示塌陷(已解,選 (a))

實作 C2 時發現、當輪修掉:phon 模板一律存成 fragment,不再有純量↔fragment 的塌陷。
細節見 §2 P93。**代價低於預估**——原判斷需要一次 rebless,實測不需要。

修的過程中發現**四個**消費端各自對分支結果比對 `PhonTemplate`,漏了其中三個
(stored filler 的自我實現、occurrence 實現、`used_slots` 收集)。已收成
`Expression::phon_base_template()` / `phon_branch_rules()` 兩個存取器,四處共用。

兩條路徑(stored filler、occurrence)拿不到 phon program,帶規則的分支在那裡
**明確報錯**而非靜默丟掉規則——那是 P93 尚未覆蓋的形狀,留給填充者選擇一併處理。

### 🔴 B1 覆蓋缺口:trait 上的模板檢查不到

實測 std 語料只冒 **1** 個 `TEMPLATE_ADJACENT_SLOTS_FUSED`(`EnglishPluralNP`),
但語料裡有 **3** 處 `}{`。另外兩處(`PrefixNegation` / `SuffixNegation`)住在
**trait** 上,而構式模板的檢查站點只走 effective **sign** —— 目前沒有任何 sign
`belongs` 這兩個 trait,缺陷因此潛伏。

不是誤報也不是誤刪,是**看不到**:作者寫一個有此缺陷的 trait 不會得到回饋,
要等到有人用它才浮現。修法是讓檢查也走帶槽的 trait,但那會與「trait 是分類
節點、內容由投影到達」的既有分工交界,需要先想清楚重複報告怎麼避免。

### 🔴 A2 副作用:`when:` 會在 phon 合法

`is_fragment_context` 同時守著 `when:`(`CaseSelection::Accumulate`)。phon 成為 fragment
context 後 `when:` 就進得來。帶規則之後累積語意**未必錯**(多分支各貢獻規則、全部套用 =
PFM 的 rule block),但這是獨立語意決定。

**本輪取保守:`when:` 維持排除 phon**,把 fragment 閘門與 `when:` 閘門拆成兩個判斷。
日後若裁定 phon 可累積,是一行改動。

### 🔴 A4:分支規則在哪跑

(a) 展開後、`build_phrase` 前自成一趟,或 (b) 排進 `phon_program` 最前面。
(b) 復用多,但巢狀推導時會套到整個 phrase 而非只有本構式的產物。

**本輪取 (a)**,與 §2.1 的循環分層一致。`word.rs:138` 的「小規則組」已有同形作法可參照。
2026-12-01 起 Sign 局部規則也走同一趟,排在分支規則之前(§2.1)。

---

## 6. 不做 / Phase 2

- **語序交替拆成獨立構式**(#7 倒裝)——補充形阻塞已解除，但語序構式拆分仍是獨立工作
- **reduplication**——上游 qy 的 capture 尚未降階實作;1→N 擴張的輸出端必須是字面符號序列,
  「複製匹配到的內容」是另一套機制
- **Romanizer 分層**——`Deromanizer:` 在所有規則前、`Romanizer:` 在所有規則後,上游已備;
  realization 產出的是音韻串,書寫形式是更下游的事
