# .lang 語義／語用編碼提案與可執行原型

日期：2026-09-22。這是 authoring 與後續擴充提案，不新增已裁定的 P 編號。

2026-09-30 更新：後續工作先採用[最小語義特徵使用規劃](semantic-features-usage-plan.md)。
下列 §3 圖結構保留為擴充方向，不再是近期實作順序。

## 1. 引擎現況與本次界線

| 面向 | 實際契約 |
|---|---|
| 表徵 | Language AST → effective Sign → DerivedToken；SemNode 是 roles 遞迴樹，prag 是純量 projection。 |
| 操作單位 | 詞彙／構式 Sign、typed enum feature、role binding、義項與衍生邊。 |
| 範圍 | 特徵屬於當前 Sign/token；filler 保留自己的快照，外層不自動繼承 filler 的 prag。 |
| 執行與衝突 | Syn → Sem → Prag → phon realization；輸入是約束，不覆寫固定值；rule/typed case 沿既有契約。 |
| 時間 | 本原型是一輪共時推導；沒有 usage event、世代、歷史時間或 discourse 更新。 |
| 確定性 | 全部確定性，無抽樣、無機率選義。 |
| 身分與來源 | 同一構式使用不同語用輸入仍保留 construction_id；SemNode.source 是來源，不是 discourse referent ID。 |
| 轉換與持久化 | .lang canonical dump/reparse；既有 SemanticDocumentV1 只交換語義；完整來源仍走 LanguageDocument。 |
| 公共入口 | compile_system / derive_with_context / evaluate_sign_with_context / apply_arguments。 |
| 驗證 | cargo test -p conlang-language --locked；範例與針對測試見 §6。 |
| 未實作 | concept 綁定與錨族運算、共指、量化／否定作用域圖、語境狀態、預設及會話含意推理。 |

依據：[P71](../specifications/Def路徑封閉清單與feature分工_v1.0.md)、
[角色與特徵](../specifications/sem_roles_self_phon_realization_v1.md)、
[語意錨層 P77–P83](../specifications/語意錨層本體論_v0.1.md)。
本次補齊 prag context 的 runtime 路徑，使已開放的 Prag typed feature 能由呼叫端約束。

## 2. 建議的 authoring 結構

沿用四維及單一 trait 分類樹。語言學分類和值域由專案／套件宣告，引擎不內建
「所有語言必須有 agent、時態、禮貌二分」等分析。

| 要編碼的內容 | 放置位置 | 範例與邊界 |
|---|---|---|
| 概念／事件類型 | `belongs FrameTrait` | Give belongs EncodingTransfer；frame 不再複製成字串 feature。 |
| 詞彙義項 | `sem.senses` | core = BOOK、log = LOGBOOK；名字是局部義項身分，右側現為 gloss。 |
| 義項衍生關係 | `sem.edges` | log from core metonymy；不表示本次使用已選 log。 |
| 參與者與子命題 | `sem.roles` | agent 綁 subject、theme 綁 object；值保留完整 SemNode。 |
| 命題特徵 | `sem.feature` | polarity、aspect 等有限域；每項須明確宣告。 |
| 常規語用特徵 | `prag.feature` | force、register；名稱及分析屬於本地語法。 |
| 語用條件及導出結果 | `prag` 的規則／case | force 決定 commitment；Prag 可讀已完成 Sem。 |
| 語用條件下的形式 | `phon.realization` | respectful 選 pa 前綴，同一深層 Sign。 |
| 本次使用的輸入 | `DerivationContext` | 提供 sem.polarity、prag.force/register；不寫回詞庫。 |

範例：[encoding.lang](../../tutorials/sem-prag-encoding/encoding.lang)。
`EncodingUtterance` 可重用，定義 finite domain 與規則；`EncodingTransfer` 定義角色契約；
`Give` 負責語法 slots 到語義 roles 的 mapping。`Report` 示範內層命題與外層言語行為分離。

這個原型中，force/register 是輸入，commitment/content-polarity 是輸出；
這是作者約定，現有 FeatureDecl **沒有 input/output 權限標記**。
API 仍允許呼叫端約束導出欄位，但規則結果若不一致必須報錯。
commitment=asserted 表示此構式約定的陳述承諾，並不判定命題為真；負命題也可以被斷言。

空值依既有 `?` 宣告表達，未指定不等於 false、neutral 或 unknown。
必要 feature 在被讀而缺值時報錯；不能把它理解成所有必要 feature 一律提前完整性檢查。
required role 在飽和推導時必須有值，optional recipient 可以缺席。
純量 polarity 只標記目前節點；它不是 `not(every(x,...))` 這類作用域表示。

## 3. 建議的下一階段 IR（尚未加入 parser）

保留現行可執行樹作基本子集；需要共指／作用域時，新增具名圖結構，不能用更多 enum
冒充結構。以下為型別草圖，**不是目前可執行的 .lang 語法**：

```text
MeaningGraph
  nodes: Map<LocalNodeId, Entity | Event | Proposition | Operator>
  roles: List<{owner: LocalNodeId, role: RoleRef, target: LocalNodeId}>
  scope: List<{operator: LocalNodeId, body: LocalNodeId}>
  sense: {source: StableSenseRef, concept: ConceptRef?, anchors: Coordinates}

PragmaticContribution
  content: LocalNodeId                     # 語義命題
  force: PackageValueRef                  # 可替換的言語行為分類
  participants: Map<RoleRef, ContextRef>   # speaker/addressee 等
  information: List<{target: LocalNodeId, status: PackageValueRef}>
  presupposes: List<LocalNodeId>           # 與 asserted content 分開

UsageContext                               # 本次使用資料，不放入詞條
  participants, referents, common_ground, question_under_discussion
```

要求：

1. 同一 referent 可被多個 role 指向；兩次使用同一詞條不自動共指。
2. role 邊可共享節點；scope 的循環須拒絕。量詞 binder 與變項引用需明確綁定，不靠字串相等。
3. information structure 指向節點或 role，不用 `focus=object` 這種改名即斷的字串。
4. 義項清單與本次選義分開。未選義時保留歧義，不能擅自拿 primary_sense 當消歧結果。
5. ConceptRef 按 P79 綁定；gloss 只作閱讀標籤。錨族可替換、版本進 lock；不計預設純量語義距離。
6. `.lang` 存常規語用貢獻；UsageContext 存當次事實。語用推理輸出另帶依據及可撤銷性。
   會話含意不可當成不可撤銷的 sem.role，也不可悄悄寫回 Language。
7. common-ground 更新是另一個具明確輸入／輸出的運算；derive 本身不暗中改談話狀態。

先實作 concept/sense 的身分及引用邊界，再實作共指／作用域，最後加入 typed pragmatic
contribution/context。每一階段都需同時處理 parser、validation、IR、printer、identity、
PrimitiveEdit/replay 與 DTO；本原型不提前宣布那些契約完成。

## 4. 交換格式與相容性

現有 `conlang.semantic/v1` 繼續表示 SemNode 樹，不往 `fields` 塞 JSON 字串。
範例執行器輸出的 `{input, surface, sem, prag, rule_count}` 是檢視報表，**不是新的持久化格式**。
`prag` 保留維度完整路徑，按 key 穩定排序；sem 沿既有 DTO。
需要存完整 token／談話時應另設版本化文件，包含局部節點身分、引用、作用域、輸入語境與來源。
未支援的 schema 或節點必須拒絕，不能退回 gloss 或丟掉 prag；不要默默改寫 semantic/v1。

## 5. 需求到證據

| 行為 | 路徑 | 最小反例／觀測 |
|---|---|---|
| 相同命題，不同言語行為 | .lang → compile_system → derive_with_context | assertion/question 表層與 SemNode 相同，commitment 不同。 |
| 語域改形式不改命題 | Prag context → realization | respectful 加 pa，sem 與 construction_id 不變。 |
| Prag 讀 Sem | polarity context → pragmatic rule | negative 成為 content-polarity，trace 記錄 Sem 讀取。 |
| 巢狀作用範圍 | token filler → Report.content | 內層 question 快照保留，外層 assertion 不覆寫它。 |
| 保留多義與衍生邊 | senses/edges → role → DTO | book 的兩義與 metonymy 邊仍存在，不自動消歧。 |
| 約束拒絕 | context validation → evaluator | 未宣告鍵、域外值、與規則結果衝突、缺值、錯類 filler。 |
| 可重現／不污染 | 同一 system 重複 derive | 插入其他語境的推導後，原 token 與表層相同。 |
| 往返 | .lang dump/reparse；Sem DTO JSON | source 往返後執行結果一致；SemNode 全內容保留。 |

## 6. 檢視與測試

於 repo 根目錄執行：

```powershell
cargo run -p conlang-language --example sem_prag_encoding --locked
cargo test -p conlang-language --test sem_prag_encoding --locked
```

| force | register | polarity | 預期表層 | commitment |
|---|---|---|---|---|
| assertion | neutral | positive | agibo | asserted |
| question | neutral | positive | agibo | unasserted |
| assertion | respectful | positive | paagibo | asserted |
| assertion | neutral | negative | agibo | asserted |

此人工微型語法刻意不替 question、negative 指派額外音形，用來證明內部差異不能只靠
表層字串驗證；不代表任何自然語言的完整分析。敬語 pa 也只是本例的形式選擇。

## 7. 本次實測（Windows，2026-09-22）

- `cargo test -p conlang-language --test sem_prag_encoding --locked`：8 passed，0 failed，0 ignored。
- `cargo run -p conlang-language --example sem_prag_encoding --locked --quiet`：成功；四組表層、
  commitment 與上表相符，每組記錄 2 條規則。
- `cargo test --workspace --locked`：重試成功，143 個測試／doc-test binary 結果合計
  1292 passed、0 failed、1 ignored、0 filtered out。略過的是 `crates/app/src/ipc.rs` 文件例。
  首次執行在 `conlang-changeset/function_loading` 啟動前遇到 Windows os error 32
  （執行檔被其他程序占用）；首次中斷未算通過。
- 新增的 example/test 檔 `rustfmt --check --edition 2021` 通過；`git diff --check` 通過。
  對兩個修改的核心檔做 rustfmt check 時，`construction.rs::require_construction` 的既有
  格式不符；修改前備份也有同一差異，故保留原有工作中的內容，未宣稱全庫格式通過。

驗證涵蓋当前工作目錄（原有未提交修改仍在），不等於乾淨 HEAD 的獨立驗收。
未另跑 Tshiatūn 獨立 workspace、前端 E2E 或其他作業系統；本次未改它們。
語意證據為 public runtime 的完整 SemNode／prag／filler 快照、規則讀取 trace、
確定性重複推導及來源／JSON 往返，無隨機 seed 或統計容差。
