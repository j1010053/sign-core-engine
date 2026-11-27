# Sign 具名形式部分：語法與預期行為（提案）

初稿：2026-11-13；修訂：2026-11-25，部分引用改用具名方括號選取。
**2026-11-28：依使用者指示實作 v1；本文保留原始設計與驗收目標。**
現行行為、範圍與限制以[實作契約](../implementation/phon-parts.md)為準；
可執行來源見[三語範例](../../tutorials/phon-parts/README.md)，證據見[驗證紀錄](../verification/phon-parts_2026-11-28.md)。
P87 已加上具名音形部分的增修，未另配置正式 P 編號。

上游：[引用／插值 P87](架構修補13_引用與插值語法統一_v0.1.md)、
[Sign／Paradigm V3](../specifications/Paradigm與SignApplication_V3.md)、
[case／fragment](../specifications/case_when與context_fragment_v2.md)、
[realization 的職責](../implementation/realization收縮與規則分支_v0.1.md)、
[Sign／trait 內容一致性](../implementation/trait-template-consistency.md)。
案例基準：[英語](../../tutorials/english-phrasal-verbs/README.md)、
[德語與漢語](../../tutorials/separable-verbs-comparison.md)。

## 1. 設計選擇

Sign 可以公開一組具名的音形材料；外層構式可分別引用這些材料。
一個部分不是新的 Sign，不自帶新的論元、義項或求值事件。

新增兩個表面能力：

1. `phon: parts:` 宣告部分的介面及模板。
2. 音形模板以 `{$slot.NAME[PART]}` 或 `{$self[PART]}` 引用部分。

原有 `{$slot.NAME}` 繼續引用 filler 的整體形式。一般 Sign 不必改成分部表示。
`parts` 的名字由語言作者定義；引擎不內建 head、particle、德語句框或漢語離合詞知識。

這是**唯讀投影**，不是一次性消耗資源。明寫兩次引用就輸出兩份形式，
但不重跑來源 Sign 的選形或語義計算。是否允許分離、插入或重疊由使用它的構式描述。

## 2. 語法

### 2.1 宣告、定義及整體形式

```lang
trait ENSeparableTransitive:
    phon:
        parts:
            head
            particle

sign GiveUpLexeme:
    belongs ENSeparableTransitive
    ENSeparableTransitive
    sem:
        senses:
            core = ABANDON
    phon:
        parts:
            head = /give/
            particle = /up/
        /{$self[head]} {$self[particle]}/
```

- 裸 `head` 宣告一個必要部分，型別固定為音形材料；不寫自由字串型別。
- `head = /give/` 定義其模板；沒有先宣告時，同時宣告與定義。
- trait 可以保留未定義的部分，交由具體 Sign 補上。
- 公開介面在無條件內容與 trait 展開後確定。Sign case／when 的 fragment 只能定義或覆寫
  已宣告的部分，不能只在某個分支新增公開名稱；條件選形不改變 slot 可見的介面。
- 同一 `parts:` block 不得重複同名項目；跨繼承／fragment 的值合併沿用既有內容優先序，
  記錄生效及被覆寫的來源。Sign 本地定義可補足或覆寫 trait 預設。
- 第一版不提供 `?` 部分。需要無聲材料時明寫 `//`，與「缺少定義」區分。
- `parts:` 外的 `/…/` 是整體模板，沒有隱含「按宣告順序串接所有部分」。
- 有 `parts:` 而沒有整體模板的 Sign 可供分部組合；對它要求整體音形時報錯。
  未使用 `parts:` 的舊 Sign，其無聲形式與既有預設行為不變。
- 部分本身也可包含原有 slot 插值或其他部分引用；例如 `head = /{$slot.stem}/`。
  第一版不新增部分專用的 `case` 語法，條件替換使用 Sign 層 fragment。

部分模板是**結構化材料表達式**，不是將最終表層字串按字數、空白或索引切片。
上例的整體形式為 `give up`；沒有受詞的詞彙引用不等於完整及物 VP。

```text
PartsBlock := 'parts:' INDENT PartEntry+ DEDENT
PartEntry  := Name | Name '=' PhonTemplate
```

`PhonTemplate` 沿用 `/…/` 材料模板；`//` 是零材料模板。
`parts:` 是 phon 內的保留子區塊；既有同名區塊若有衝突，採納時須提供明確遷移診斷，
不能將原有規則區塊靜默解讀成部分宣告。

### 2.2 引用範圍

```text
PhonPartRef       := Subject '[' PartName ']'
Subject           := '$self' | '$slot.' Name
PartName          := Identifier
PhonInterpolation := '{' '$slot.' Name '}' | '{' PhonPartRef '}'
```

這是原有插值的增量；既有完整 Sign application 的 `.phon.ret` 拼法保留。
`[head]` 的 head 是靜態部分名稱，不是變數求值；引用值的型別固定為音形材料。
`$slot.verb[head]` 是引用，`{$slot.verb[head]}` 才是在模板中求值並嵌入，不能省略 `{}`。
canonical printer 一律輸出不帶引號的名稱，例如 `[head]`。

| 寫法 | 預期行為 |
|---|---|
| `{$slot.verb}` | 使用 verb 的整體模板 |
| `{$slot.verb[head]}` | 使用這一次 verb occurrence 的 head |
| `{$self[head]}` | 展開自己已定義的 head；不重新呼叫自己 |
| `{$self}` 寫在 phon 模板中 | 仍非法，避免整體自我嵌入 |
| `{$slot.verb.syn.tense}` 寫在 phon 模板中 | 仍非法，不把 enum 自動轉成音形 |
| `{$slot.verb.slot.stem[head]}` | 非法；不開放任意後代導覽 |
| `{$slot.verb[0]}`、`{$slot.verb[]}` | 非法；沒有位置索引，也不用空括號代表整體 |
| `{$slot.verb["head"]}`、`{$slot.verb[$slot.key]}` | 非法；只接受裸識別字名稱，不接受字串或動態選取 |
| `{$slot.verb[head][0]}`、`{$slot.verb[head:tail]}` | 非法；部分不是可再索引的陣列，不提供切片 |
| `F(...)[head]` | 第一版不新增此語法；先將呼叫結果綁到 slot，再取部分 |
| 部分引用用於 sem role 或 Sign application 的 Sign 引數 | 型別錯誤；音形材料不是 Sign |

`[PART]` 是接在 Sign 主體後的封閉、具型別形式選擇器，並非開放一般 `phon.field = value`，
也不是通用 Sign 成員存取。語意固定指向該 Sign 的 `phon: parts:` 介面；在 sem 位置不改讀語義部分。
必須增修 P87：phon 模板增加這一種主體選取形式，其他插值位置仍依原有 expected type。
`$self` 的局部部分引用只允許無環的材料依賴，不推翻整體自我嵌入的禁令。

與既有方括號的分工如下：

- `Trait[0]` 仍是宣告／掛載位置的 trait block 索引；`Trait[]` 的整體掛載語意不變。
- `verb [Verb]` 仍是 slot 的型別限制，`case [syn.position]` 仍是 case 的 selector 表。
- `$self.syn.a[k]` 等既有 feature 路徑仍依原有鍵名規則處理，不因本案取得索引能力。
- 新選取只接在 `$self` 或 `$slot.NAME` 主體之後，並限於音形插值及 §7 的位置約束。
  AST 應保存獨立的 PartRef，不把 `[head]` 混入 slot 名或 scalar feature 路徑字串。

本次修訂取代早稿的 `.phon.parts.head`；第一版不保留該拼法或 `.phon.head`／`.out.head` 別名。
部分名稱位於獨立的 parts 介面，不會與 `.phon.ret` 的投影名稱混淆。

### 2.3 介面、封裝與再公開

slot 的型別必須保證被引用部分存在。例如 `[ENSeparableTransitive]` 保證 head、particle；
若只宣告成沒有此介面的泛用 `[Verb]`，不能因某次 filler 恰好有 head 就通過靜態檢查。
Sign 實例型別亦可提供介面。Paradigm 仍選完整 Sign；被選結果須符合消費者要求的介面。

`parts:` 中的名稱全部屬公開形式介面，沒有額外的逐部分 export 語法。
跨套件仍遵守來源 Sign／trait 的既有可見性；parts 不讓私有宣告變得可呼叫。
未公開的內部材料可留在子 Sign／slot，不因它有相似名字而變得可定址。

較外層若要使用更深的部分，中間 Sign 必須明確再公開：

```lang
phon:
    parts:
        finite = /{$slot.predicate[head]}/
        rest = /{$slot.predicate[particle]}/
```

每次只跨一個 slot 邊界；再公開不建立新的詞項或複製語義節點。
如需維持一組材料的內部完整性，可將整組定義成單一部分，不公開其內部各段。
這不自動提供長距離抽取、島限制或移位鏈。

## 3. 求值與輸出契約

### 3.1 同一次 occurrence、同一份選擇結果

```text
建立填槽與 feature／case 的依賴，處理既有 deferred autofill
  → 選出消費者分支，將其 slot_features 加到來源 occurrence
  → 在確定的 context 下完成來源的 Syn／Sem／Prag、Sign case／when 與必要角色檢查
  → 凍結這次 occurrence 的有效部分定義
  → 解決部分依賴，取得材料及來源映射
  → 消費者模板排列材料，檢查其形式約束
  → 對組合後材料執行既有、適用的 realization 與音韻流程
  → surface 與 trace
```

上述箭頭表達依賴，不新增第二套 Sign 求值器。沿用既有 Syn → Sem → Prag、case 的
選擇及錯誤語意；**不能據此假定現有填槽時機已經足夠**。材料需求必須等來源的 context
確定後才完成，並區分「要求整體」與「要求部分」。

例如 §5 的 DEClause 先按自己的 position 選分支，將 `verb.position = final` 傳入，
Aufstehen3sg 才能選出 right=/aufsteht/。不得先在缺少 position 的 context 中要求它
輸出，也不得先用 base 的 /steht/、/auf/ 再補上 feature。若消費者的選擇反過來依賴
尚待這個選擇才能確定的來源值，形成相依循環，須明確報錯；不猜分支或引入隱含反覆求解。
這是本提案的排程實作與驗收要求，不宣稱已由現有 slot_features 自動滿足。

- 部分投影先要求來源 Sign 完成既有求值及必要填槽。未飽和值可繼續保存、補填，
  但不能藉取 head 繞過它尚缺的 required slot／role。
- 介面中的必要部分都須有有效定義；不能只讀已定義的 head 而藏起未定義的 particle。
  靜態可判定的缺漏在 compile 報錯；條件合併後才可判定的缺漏在執行時報錯。
- Sign case 命中後的硬約束失敗仍是 Error，不改試 base，不回傳部分成功結果。
- Sign fragment 可覆寫若干部分，未覆寫者保留基底；所有合併完成後才公開結果。
  `when` 沿用 frozen matching／ordered merge，不逐支輸出中間版本。
- 重複讀取快取的是同一次 occurrence 的選擇結果。快取不能只以 SignId 為鍵；
  同一詞項在兩個 slot、有不同 context 時，須是兩次獨立的 occurrence。
- 不同部分不獨立選 Paradigm、不各自重跑語義規則，也不各自抽樣。
- 依賴成環時報錯；可靜態判定者提早拒絕，其餘檢查實際選中分支的依賴圖。
  未命中分支的材料不求值。
- 改變 occurrence 條件後須從其既有 deep baseline 重新取得一致結果，不能沿用舊 head
  再搭配新 particle。來源 Language／stored Sign 不變。

### 3.2 明寫什麼，就輸出什麼

```lang
phon:
    /{$slot.word[head]}{$slot.word[head]}{$slot.word[tail]}/
```

這明確要求 head 兩次、tail 一次；可以表達 AAB。兩份 head 共享來源，
各有獨立的表層出現位置。它們不是兩次 Sign application 或兩個語義事件。

本提案**不增加通用的「全部部分恰好輸出一次」檢查**：

- 缺少部分的定義是錯誤；已定義但未引用不是錯誤，也不自動補到句尾。
- 重複引用是顯式要求，不自動去重。重疊所需的語義由構式另行編碼。
- 同時寫整體及其部分，會依字面產生重複材料；trace 必須顯示兩個輸出位置。
  可給重複材料提示，但不一律禁止合法的回聲／重疊構式。
- 型別檢查能保證介面及引用正確，不能代替作者決定自然語言的合法排列。
  某個語言套件要保證必現、不可重複等性質，應由其構式模板與負例驗收。

生產者的整體模板只規定其**整體使用時**的排列。取出公開部分後，採用的是消費者的
形式組合；不把生產者整體模板的局部 `before` 偷換成跨界永久不變量。
其 feature、型別、飽和度與語義契約仍須成立。

### 3.3 音韻邊界與第一版限制

部分不是音變後的 `.phon.surface`。空白、`+` 與既有邊界語意由材料模板保留；
投影本身不自動插入空白或詞幹縫。連寫、詞界與形態邊界不能只靠最後字串猜回來。

第一版要求分部生產者的材料介面可以明確解釋：

- 有 `parts:` 的 Sign 不同時接受**作用於其整體的局部 phon 規則或 `realization:`**。
  編譯時明確報作用域未定義，避免整體使用與分部使用悄悄得到不同詞形。
- 需要局部詞形變化時，可先以既有子 Sign／Paradigm 選好詞形，再把該子 Sign 的
  材料放進 head 等部分；子 Sign 自己的完整詞形流程仍須正確執行一次。
- 全語的 phon 規則仍對最終組合的材料、按其 stem／word／phrase 邊界執行；
  global 規則不因此重複編入每個部分。
- 消費者若只產整體形式，可以沿用其適用的整體 realization；若它也公開 parts，
  同樣遵守上述限制，不能在再公開時默默跳過整體規則。

這項限制可在日後有明確的「規則作用於哪個材料域」契約時解除。
本提案不綁入[跨界表層／唯讀範圍提案](架構修補13_跨界表層回傳與唯讀範圍_v0.1_提案.md)，
也不宣稱能把任意既有整詞音變無損拆到各部分。

## 4. 英語：詞項介面與受詞位置分開描述

下列片段省略診斷 Symbol 表；`PVObject`、`plan`、`meeting`、`it` 沿用英語案例。
`ENSeparableTransitive` 與 `GiveUpLexeme` 見 §2。

```lang
sign PutOffLexeme:
    belongs ENSeparableTransitive
    ENSeparableTransitive
    sem:
        senses:
            core = POSTPONE
    phon:
        parts:
            head = /put/
            particle = /off/
        /{$self[head]} {$self[particle]}/

sign ParticleVP:
    syn:
        slots:
            verb [ENSeparableTransitive]
            object [PVObject]
        feature:
            order = enum(joined, split)
    sem:
        roles:
            predicate [ENSeparableTransitive]
            predicate = {$slot.verb}
            theme [PVObject]
            theme = {$slot.object}
    phon:
        /{$slot.verb[head]} {$slot.verb[particle]} {$slot.object}/
    case [syn.order]:
        [joined]:
            syn:
                slot_features:
                    object.form = full
        base:
            phon:
                /{$slot.verb[head]} {$slot.object} {$slot.verb[particle]}/
```

| verb／object／order | 預期 |
|---|---|
| GiveUpLexeme／plan／joined | `give up the plan` |
| GiveUpLexeme／plan／split | `give the plan up` |
| GiveUpLexeme／it／split | `give it up` |
| GiveUpLexeme／it／joined | feature 衝突；不得退回 split |
| PutOffLexeme／meeting／split | `put the meeting off` |
| 缺 object 或 order | 必填輸入錯誤；無 surface |
| 沿用既有 LookAfter 填 verb | 不屬於 ENSeparableTransitive；型別錯誤 |

`LookAfter` 即使因其他用途公開形式部分，也不會自動取得 ENSeparableTransitive 分類。
`GiveUpIntransitive` 的另一義項／配價亦不自動取得此介面。

這裡刻意將詞項與 VP 分成兩層：ABANDON 位於 predicate 的來源詞項，theme 位於 VP。
這是可觀察的建模選擇，**不是舊 GiveUp 的根 SignId／Sem 樹無修改遷移**。
採納前須決定既有套件是否遷移；既有單一構式模板仍可保留。
不論哪一種建模，head 與 particle 的讀取本身都不建立新語義節點。

## 5. 德語：同一介面供句框排列

仍限制三單、主詞前置的 V2、一般 V1 問句與 dass 句末診斷。
`DEThirdSingular`、`DETemporal`、`er`、`early` 沿用既有德語案例。

```lang
trait DEVerbFrame:
    syn:
        feature:
            position = enum(v2, v1, final)
    phon:
        parts:
            left
            right

sign Aufstehen3sg:
    belongs DEVerbFrame
    DEVerbFrame
    sem:
        senses:
            core = GET_UP
    phon:
        parts:
            left = /steht/
            right = /auf/
    case [syn.position]:
        [final]:
            phon:
                parts:
                    left = //
                    right = /aufsteht/
        base:

sign DEClause:
    syn:
        slots:
            subject [DEThirdSingular]
            verb [DEVerbFrame]
            middle [DETemporal]?
        feature:
            position = enum(v2, v1, final)
    sem:
        roles:
            participant [DEThirdSingular]
            participant = {$slot.subject}
            predicate [DEVerbFrame]
            predicate = {$slot.verb}
            time [DETemporal]?
            time = {$slot.middle}
    prag:
        feature:
            force = enum(assertion, question, embedded)
            force =
                case [syn.position]:
                    [v1]: question
                    [final]: embedded
                    base: assertion
    phon:
        /{$slot.subject} {$slot.verb[left]} {$slot.middle} {$slot.verb[right]}/
    case [syn.position]:
        [v1]:
            syn:
                slot_features:
                    verb.position = v1
            phon:
                /{$slot.verb[left]} {$slot.subject} {$slot.middle} {$slot.verb[right]}/
        [final]:
            syn:
                slot_features:
                    verb.position = final
            phon:
                /dass {$slot.subject} {$slot.middle} {$slot.verb[right]}/
        base:
            syn:
                slot_features:
                    verb.position = v2
```

| position，subject=er，verb=Aufstehen3sg，middle=early | 預期 |
|---|---|
| v2 | `er steht heute früh auf` |
| v1 | `steht er heute früh auf` |
| final | `dass er heute früh aufsteht` |

`position` 以現有 `slot_features` 的字面值傳入；沒有偷增 `$self` feature RHS 語法。
`Aufstehen3sg` 未提供整體模板，故只能在這個介面中組合；直接要求它的整體輸出應報錯。
這不妨礙未來另加一個明確的詞典形／整體模板。

句框介面不是「所有動詞都拆詞幹＋前綴」：

| 詞項／動詞群，v2 | left | right |
|---|---|---|
| aufstehen 三單 | steht | auf |
| verstehen 三單 | versteht | 空材料 |
| muss + aufstehen | muss | aufstehen |
| ist + aufgestanden | ist | aufgestanden |

後三列是後續資料案例，並未由上面的 Aufstehen3sg 定義自動導出。
及物理解義需有要求 object 的構式；上面的 DEClause 不宣稱覆蓋該配價。
`aufzustehen`／`aufgestanden` 的形態選擇仍交由詞形規則／Paradigm；
可分與不可分 umfahren 的義項、詞形及重音資訊仍須區分。

## 6. 漢語：顯式插入與部分重疊

省略 Symbol 表；`ZHPerson`、`ta` 沿用既有漢語案例。

```lang
trait ZHVOForm:
    phon:
        parts:
            head
            tail

sign XiZaoLexeme:
    belongs ZHVOForm
    ZHVOForm
    sem:
        senses:
            core = BATHE
    phon:
        parts:
            head = /洗/
            tail = /澡/
        /{$self[head]}{$self[tail]}/

sign Bathing:
    syn:
        slots:
            actor [ZHPerson]
            word [XiZaoLexeme]
        feature:
            expansion = enum(bare, perfective, aab)
    sem:
        roles:
            agent [ZHPerson]
            agent = {$slot.actor}
            predicate [XiZaoLexeme]
            predicate = {$slot.word}
        feature:
            aspect = enum(unmarked, perfective)
            aspect =
                case [syn.expansion]:
                    [perfective]: perfective
                    base: unmarked
            event_size = enum(unmarked, delimitative)
            event_size =
                case [syn.expansion]:
                    [aab]: delimitative
                    base: unmarked
    phon:
        /{$slot.actor}{$slot.word[head]}{$slot.word[tail]}/
    case [syn.expansion]:
        [perfective]:
            phon:
                /{$slot.actor}{$slot.word[head]}了{$slot.word[tail]}/
        [aab]:
            phon:
                /{$slot.actor}{$slot.word[head]}{$slot.word[head]}{$slot.word[tail]}/
        base:
```

| expansion，actor=ta，word=XiZaoLexeme | 表層 | 語義 |
|---|---|---|
| bare | 他洗澡 | aspect=unmarked，event_size=unmarked |
| perfective | 他洗了澡 | aspect=perfective |
| aab | 他洗洗澡 | event_size=delimitative；一個 BATHE predicate |
| abab | feature 值域錯誤 | 不自動改成 bare 或 aab |

這是指定讀法的診斷，沒有宣稱字形重複就能自動推導語義或真實語音。
範例明確填入 word；不依賴父層 expansion 自動傳入詞項，也不以 parts 暗中修正
現有零引數 autofill 的 context 傳遞問題。
`word [XiZaoLexeme]` 使用現有 Sign 實例型別：具有同樣 head／tail 的「見面」
也不能因此填入 Bathing。可在需要時以更廣的、明確授權擴展的 trait 取代此限制。

「見他一面」「見過三次面」「幫他的忙」仍由各自構式要求 partner／count／beneficiary，
並將參與者保留在 Sem 中。不能新增一個無型別、任意文字的 gap 就宣稱已涵蓋離合詞。
動詞後的體標記與句末「了」亦保留不同的選擇與語義／語用處理。

## 7. `before`／`adjacent` 的增量

新增的運算元與音形插值共用同一個 PartRef 型別：

```lang
syn:
    constraints:
        before($slot.verb[head], $slot.object)
        before($slot.object, $slot.verb[particle])
```

此例應放在 split 構式或 split 的 Sign fragment 內，不能無條件加到 joined 分支。
沿用 predicate 名稱，不把部分偽裝成新的 syn slot。

- 新式形式檢查在消費者材料組合後、音韻改寫前，使用帶來源的實際位置。
- 第一版的新式運算元各須對應**唯一、非空、連續的材料出現區間**。
  未出現、空材料或多次出現皆明確報錯，不默取第一次。
- `before(a,b)` 要求 a 的整個區間先於 b；`adjacent(a,b)` 要求兩區間相鄰，方向不限。
  字面插入的有聲材料也會阻斷相鄰；空白／接縫本身不算另一個材料成分。
- AAB 可合法重複 head，但若另寫針對 head 的單一位置約束，會因多次出現而不明確。
  `[head]` 選的是部分名稱，不是其第幾次出現；第一版不加數字索引、第二組方括號或
  隱含全稱／存在量化，可重整模板為具名的較大部分。
- 在含分部引用的新模板中，`$slot.verb` 的位置不能自動等同於其所有部分的包絡範圍。
  若沒有整體插值位置，應改寫為具體部分的約束；不靜默跳過。
- 完全未使用新語法的既有模板／運算元保留舊行為。本案不悄悄重定義全部舊約束。
- 可選成分或空部分需要分支處理：只有在實際有位置的分支加入新式位置約束。

這些檢查只回答該構式的材料排列，不宣稱已驗證音變後每個音段仍保持原位置。

## 8. 錯誤與 trace

以下是原設計的診斷分類；v1 的實際實作與測試入口見上述實作契約及驗證紀錄。

| 情形 | 擬議結果 |
|---|---|
| 同一 parts block 重名 | `PHON_PART_DUPLICATE`，compile error |
| 數字、空括號、字串、動態鍵、切片或連續索引 | `PHON_PART_INVALID_SELECTOR`，compile error |
| slot 型別未提供所引用部分 | `PHON_PART_INTERFACE_MISMATCH`，compile error |
| 分支才新增公開部分名稱 | `PHON_PART_INTERFACE_MISMATCH`，要求移至無條件介面宣告 |
| 部分未定義 | `PHON_PART_UNBOUND`；可靜態確定時 compile，否則選形後 Error |
| 要求分部 Sign 的整體，而未定義整體模板 | `PHON_WHOLE_UNDEFINED`，無 surface |
| 部分依賴成環 | `PHON_PART_CYCLE`，含循環路徑 |
| 消費者分支與來源 context 相依成環 | `PHON_PART_CONTEXT_CYCLE`，含相依路徑；不猜 base |
| 部分出現在非音形型別位置 | `PHON_PART_WRONG_CONTEXT` |
| 分部生產者有無法定域的整體局部 phon 規則 | `PHON_PART_RULE_SCOPE_UNDEFINED` |
| 新式位置運算元沒有非空位置／有多次位置 | `PHON_FORM_POSITION_MISSING`／`PHON_FORM_POSITION_AMBIGUOUS` |
| required slot／role、feature、選中 case 結果錯誤 | 沿用現有錯誤，不包裝成「找不到部分」 |

trace 至少保存：來源 SignId、occurrence 路徑、有效 context／選中分支、部分名稱、
定義來源 NodeId／source span、每次引用位置、組合後的材料區間與界標。
部分再公開保留來源鏈；重複發音保留各出現位置，但不重複紀錄語義求值。
聲音被刪除／合併時，由後續音韻 trace 說明，不反向修改來源部分。

## 9. 實作範圍與驗收

引擎輪廓：不可變 Language／Sign、typed slot 與四維 token；本案是確定性共時材料組合。
歷時編輯與來源持久化仍沿用現有身分、四原語及 replay 模型；沒有新增時間軸、人口模型或抽樣策略。

| 層 | 必須接通的行為 |
|---|---|
| parser／AST／printer | parts 宣告與定義、`Subject[PartName]` 的獨立 PartRef、canonical round-trip；不與 trait 索引或 feature 路徑混淆，一般 phon Def 仍封閉 |
| trait／型別／作用域 | 直接 Sign 與 trait 展開等價；套件、具名實參、Sign 實例與 Paradigm 結果的介面檢查 |
| case／occurrence | 共用現有求值器；先完成消費者分支的 occurrence 約束，再選來源部分；stored／derived filler 同行為，相依循環明確拒絕 |
| 材料／限制 | 保留引用與來源至組合完成；空材料、重複、再公開、部分位置與邊界 |
| 音韻 | 不重跑 owner 語義或局部詞形；全語 stage 域依最終材料界標；無定域能力時明確拒絕 |
| identity／edit | parts 節點有來源 NodeId；部分不是 SignId；rename 須更新已綁定引用，不能全域文字替換 |
| 持久化／API／CLI | source／sidecar／replay 保留部分與來源；型別化查詢與 trace；不把部分混入 scalar feature 表 |

以下保留原始驗收目標；已執行的案例、計數及未驗範圍另見驗證紀錄，不從此清單推定通過：

1. 三語正例及近失敗例走完整 `derive` 與 CLI；case 命中失敗不回退。
2. 同一 Sign 兩部分讀取只求值一次；同 Sign 不同 occurrence／context 不共用錯誤快取。
   德語三種 position 均須先傳入再選部分；不得讀到 context 未定時的 base 版本。
3. 部分循環、缺定義、缺整體模板、錯型別、私有後代導覽都明確失敗。
   具名方括號引用須與舊式 trait 掛載、slot 型別及 case selector 共存；拒絕數字、空括號、
   字串、動態鍵、連續索引、切片及非音形位置，不能只讓 parser 接受表面字串。
4. AAB 的 head 有兩個形式位置、同一來源及一個 predicate；有意省略已定義部分不自動補出。
5. 明確區分完整詞項的語義、構式新增的體／量／語用，以及表層重複。
6. `+`、空白、連寫、空材料、跨接縫規則及多詞部分；不能只驗最終正字法字串。
7. 直接 Sign／抽成 trait／泛型實例／儲存重載的內容行為一致；來源與 occurrence 身分符合契約。
8. 修改部分名或定義後，dump／parse／`.chg`／replay／package digest／cache 取得一致結果。
9. 既有未使用 parts 的三語案例維持結果；它們現有的 26 項測試只能作舊能力基準，
   不能當作新語法已通過驗證的證據。

v1 已修改 `.lang` parser 與 runtime。例子的正字法沿用現有診斷範圍；全套德語形態、
普通話真實音韻、任意循環音韻、長距離抽取及自動移位分析均不由本提案宣告完成。
