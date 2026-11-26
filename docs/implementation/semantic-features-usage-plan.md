# 最小語義特徵：使用規劃

日期：2026-09-30。依本次討論，先以簡單語義特徵作為 authoring 基礎。
本文件是使用規劃，不新增引擎語法或 P 系列決策；frame、映射與 TDA 延後。
它調整 `sem-prag-encoding-proposal.md` 的後續工作順序，不廢除已有 roles 或 senses。

## 1. 最小契約

語義描述是一份稀疏的 `特徵名稱 → 值` 對照表。
特徵先宣告有限值域；第一版撰寫慣例只用單值 enum，二元性質以 enum(yes, no) 表示。
不用向量座標、浮點程度、特徵機率或隱式概念推理作為基礎。

- 特徵名稱和值由作者／套件定義，不是引擎內建的普遍語義原子。
- 值域宣告不等於賦值；enum 的宣告順序不表示大小、距離或演化方向。
- 相同特徵表可以出現在不同 Sign；它不是完整詞義，也不是身分識別碼。
- `?` 表示允許缺值。缺值表示未編碼，不自動區分未知與不適用，也不等於 no。
- 若某項研究需要區分未知／不適用，應另訂該特徵的值域或適用契約；不要全域插入 unknown。
- 不使用 `a | b` 表示兩個義項。現有引擎的候選值能力不作本階段的多義表示。

每個特徵在說明文件中至少列出：定義、適用對象、各值的判準、正例／反例、缺值處置。
這些說明先用文件或註解承載；現有 FeatureDecl 沒有這組 metadata。

## 2. 從小型局部清單開始

以下只是示範分析，不宣稱是跨語言標準，也不要求每個 Sign 擁有所有欄位。

| 特徵 | 值域 | 作者需要給出的判準 |
|---|---|---|
| animate | yes, no | 該分析中，這個義項是否描述有生命的對象。 |
| human | yes, no | 該義項是否限定人類；不能只憑 animate 自動推得。 |
| concrete | yes, no | 該義項是否描述具體對象；邊界案例由作者說明。 |

先用這三項驗證撰寫、繼承、組合和比較流程；事件、情感、評價等有需要再建立各自 schema。
語義特徵不冒充詞性：名詞／動詞分類仍沿用既有 belongs，不新增 sem.pos。
register、politeness 等使用條件留在 prag，不混進這份語義表。

## 3. 宣告與賦值

以下採用現有 .lang 寫法，是最小撰寫示意；不含 phon，也不宣稱它能單獨產生表層。

```lang
trait EntityDescription:
    sem:
        feature:
            animate = enum(yes, no)
            human = enum(yes, no)?
            concrete = enum(yes, no)?

sign person:
    belongs EntityDescription
    sem:
        senses:
            core = PERSON
        feature:
            animate = yes
            human = yes
            concrete = yes

sign dog:
    belongs EntityDescription
    sem:
        senses:
            core = DOG
        feature:
            animate = yes
            human = no
            concrete = yes
```

`EntityDescription` 是重用 schema 的 trait；其名稱與清單皆可由專案替換。
gloss 供人閱讀，不參與自動推論。系統不會因讀到 PERSON 就自行補 human=yes。
`animate` 無 `?`：在主體上有宣告而被讀取時缺值，按 P75 報錯；不是編譯時要求所有值已填滿。
`human`／`concrete` 有 `?`：允許未描述，但不能因此把缺值與 no 合併。

共用值也可放在 trait；第一版以共享宣告為主，固定值盡量明寫在 Sign，方便檢視。
多重繼承的衝突沿用現行解析 precedence／診斷，不能把 trait 系統誤當邏輯一致性證明器。

## 4. 五種使用方式

| 使用 | 寫法／行為 | 界線 |
|---|---|---|
| 描述 | `animate = yes` | 指定這個語義單位的性質，不是所有使用場合的世界事實。 |
| 重用 | `belongs EntityDescription` | 重用宣告；不靠欄位名稱猜測分類。 |
| 條件讀取 | `$slot.subject.sem.animate == yes` | 沿用 guard／case；單獨讀取不等於禁止其他 filler。 |
| 顯式傳遞 | `animate => $slot.head.sem.animate` | 目標需宣告；適用於作者認為語義中心會傳遞此性質的構式。 |
| 顯式導出 | 依已知特徵的 case／rule 算出另一特徵 | 規則放在本地語法；引擎不硬寫 human ⇒ animate 等知識。 |

組合時不自動聯集全部 filler 特徵。例如「石頭獅子」不能因獅子 animate=yes，
就不經規則把整個構式標成 animate=yes。要保留參與者內部結構時仍可用既有 roles；
本階段不把 agent/theme 等關係攤平成一堆同名純量。

`DerivationContext` 可以補入尚未指定的特徵並檢查約束，但不是任意覆寫固定詞義的工具。
固定值與輸入不同會衝突。需要新的解讀時應用另一個語義單位或明確的構式規則。

## 5. 多義與作用範圍

目前 sem.feature 屬於 Sign／導出 token，並不屬於 `sem.senses` 裡的個別 Sense。
因此，若多義詞的各義特徵不同，第一版以不同 Sign 表示不同義，phon 可以相同。
這是現有引擎上的暫時撰寫慣例，不主張多義在語言學上就是同音異詞。
若拆分前已存在同一詞的義項網絡，不能為了套用此慣例自動遷移或丟掉原有關係。

若需要在同一 lexical identity 內保存各義的特徵，下一步應實作 sense-local feature，
再處理對應的引用、printer、驗證與遷移；不要把差異藏進 gloss 或人造的 sense1-animate 欄位。

## 6. 比較、演化與 TDA 的位置

第一版比較同一 schema 下的同名特徵，只回報：

- 雙方都有值且相同；
- 雙方都有值但不同；
- 僅一方有值；
- 雙方皆未描述。

不預設加權總分，不把缺值算作最大差異，不把 enum 當連續數值。
共同覆蓋太低時不能宣稱語義相近；特徵全相同也只能稱「這組特徵無法區分」。
比較報表是待接的使用面，本次不宣稱已新增查詢 API。

歷時變化可作用於特徵賦值、規則或 schema，沿既有 checked edits／ChangeSet 保留歷史；
特徵改名或值域改變需同步處理 consumers，不能純字串替換後假設相容。
由人工編輯或未來模擬器提出變更，不影響表示形式。
改一個 enum 只表示該項描述改變，不能直接宣稱已發生隱喻或語義廣化。

TDA 先作外部分析：需要先明訂分析單位、特徵選擇、類別值的距離／編碼及缺值策略。
例如 one-hot 或 Hamming 距離都是額外選擇，不是 enum 自帶的幾何。
現在不將拓樸數值加入詞義表，也不由 TDA 自動補語義特徵。

## 7. 實作順序與驗收出口

1. 建立小型 schema 說明及 10–20 個單義範例，含相同特徵但不同意義的對照。
2. 做有效特徵檢視，列出值及其來源：本地、繼承、規則導出或本次輸入。
   來源檢視需確認／補齊目前 API 的資料，不預設現有 SemNode 已帶完整逐特徵 provenance。
3. 做同 schema 的逐項比較，保留缺值與覆蓋度，暫不給總分。
4. 驗證一個中心特徵傳遞構式、一個不傳遞的對照，以及一次特徵修改後的重算／replay。
5. 實際需要不同義的獨立特徵時，再加入 sense-local feature；其後才考慮 frame 與拓樸擴充。

驗收需包含：域外值與未宣告特徵被拒、optional 缺席不等於 no、必要讀取缺值報錯、
規則不污染原始 filler、相同表層可有不同特徵、相同特徵不合併身分，以及 dump／JSON 往返。

本次交付限規劃文件，未修改引擎或新增已實作能力。現有行為依據：
[typed feature 與 roles](../specifications/sem_roles_self_phon_realization_v1.md)、
[P75 缺席契約](../specifications/feature缺席語意與optional標記_v1.0.md)。
