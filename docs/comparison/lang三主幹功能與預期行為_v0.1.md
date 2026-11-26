# `.lang` 三主幹：功能與預期行為

> 整理日期：2026-09-12。這是既有文件的導覽與契約整理，不新增裁定、不取代原規格。
> 「文件規定」不等於已驗證實作；後續程式碼與測試稽核見 [實作與使用者語法檢查](Paradigm與realization實作及語法檢查_2026-09-12.md)。未修改引擎。
> 文件未定義、提案未裁定及版本衝突集中於末節，等待擁有者確認。

## 1. 整體分工

| 主幹 | 負責的問題 | 內容與結果 | 身分 |
|---|---|---|---|
| trait | 這是什麼類別？共用什麼契約與行為？ | 分類、schema、預設值、模板、規則；內容進入使用者 Sign | trait 本身不是可發音 Sign |
| Sign（含 FP） | 這個形式與意義如何配對、組合、求值？ | 四維 Sign value；可飽和或保留未填參數 | stored Sign／deep construction 的 SignId 與推導 provenance 分開 |
| Paradigm | 這組特徵應使用哪個既有成員？ | 依 feature bundle 選出完整成員 Sign | 關係有 ParadigmId；結果保留成員 SignId |

`.lang` 儲存有限的共時語言知識；不儲存無限組合結果，也不把最終 phon surface 寫回 Sign。
詞根、詞綴、詞與句構式均使用 Sign，不另設詞級專屬的組合本體。
歷時編輯、年代與證據資料由 `.chg`、演化圖及 Evidence／Attestation 等邊界處理。

**realization 的終局是只剩規則。** 成員／填充者的選擇由 Paradigm 承擔，槽的排列由 Sign
構式的深層模板承擔，realization 收縮到受範疇條件控制的音段變換。
下面提及 `(base, rules)` 與模板替換時，是在記錄仍保留的過渡期表面能力，不能讀作終局職責。

依據：[V3 三種本體](../specifications/Paradigm與SignApplication_V3.md)、[共時教學](../../tutorials/共時lang語法教學_v1.md)。

## 2. trait：分類、契約與內容展開

| 功能 | 文件中的預期行為 |
|---|---|
| `belongs T` | 宣告分類關係；ontology 為單一、維度中立的分類系統，四維是內容投影，不能另造四棵分類樹。 |
| 顯式 mount | `T[0]` 指定第 0 塊的展開位置，`T`／`T[]` 展開全部塊；`==` 分塊。實作要求分塊引用時列齊所有塊，不能任選子集。 |
| 普通 trait | 可包含 Sign body 的契約與內容；不是 runtime callable，不以 `T()` 產生 Sign。 |
| `marker trait` | 永遠無內容的分類契約；不能帶 type parameter，不能同時為 global。 |
| `global trait` | 每份有效語言至多一個；多個為 `GLOBAL_TRAIT_SELECTION_REQUIRED`。不必逐 Sign 顯式引用。 |
| global 內容 | slot、feature／role schema、預設值與 Syn／Sem／Prag 行為自動提供給每個 Sign；值優先序為 global < 特定 trait < Sign 本地。 |
| global phon | global 的繼承鏈 phon 規則只進 Compiled Grammar 一次，不能又在每個 Sign 作局部音系重跑。 |
| 參數化 | `trait Agreement<C, T>:`；具體類別放在 `belongs Agreement<Nominal, Predicate>`。參數替換在 rename 與衝突檢查之前。 |
| bound 與作用域 | `<C: Entity>` 限制實參為 Entity 或其子類；只有本 trait 宣告的名字才是參數，不能靠大寫猜測。 |
| 部分填入 | trait 可以向外傳播自由型別參數，Sign 必須全部填完。這與 Sign 的 runtime slot partial application 是兩件事。 |
| 匿名分支內使用 | 只有 SignContext 可以展開 trait；Syn／Sem／Prag／PhonContext 都不能直接展開 trait。 |

**feature 值的並列合併以較新的 I30 為準**：每個直接 belongs 的 trait 先解完自己的祖先與覆寫，
不同並列包提供不同值時取候選聯集，不以距離、書寫序或 package priority 偷選 winner。
Sign 顯式值仍最高；構式對 filler 的要求與候選值域求交，在 occurrence 局部收斂，不回寫 stored Sign。
空交集為衝突，未定案聯集為合法狀態（Info）。
此規則不能直接推廣到所有鍵控項目：FeatureDecl、slot、role 等另有契約；一般 Def 仍有單字串表示限制。
教學的通用 precedence 敘述不能再套在並列 feature 值上。並列特化與同名合併尚有待裁定項，見 §6。
依據：[I30](../implementation/05_M0實作參照_v1.0.md)。

**內容通道尚有文件狀態落差。**「投影停止供給內容」提案預期：有 mount 時僅 mount 供給內容；
沒有 mount 時在 `belongs` 處展開全部塊，兩者互斥。本地與套件 trait 行為相同。
該文件仍標未裁定，不能將這一終局直接當成已驗證的現行實作。

依據：[教學 §2、§5](../../tutorials/共時lang語法教學_v1.md)、[參數化 trait](../specifications/參數化trait宣告_v0.1.md)、[投影提案](../architecture/投影停止供給內容_v0.1_提案.md)、[global 契約](../specifications/Paradigm與SignApplication_V3.md)。

## 3. Sign：四維值與 FP 套用

### 3.1 四維資料與組合契約

| 部位 | 功能與預期行為 |
|---|---|
| `syn` | typed feature、slot interface、slot mapping 與共時計算。slot 為 callable 的參數。 |
| `sem` | frame 分類、typed feature、遞迴 role 與 binding；required role 在飽和推導時必須填滿。 |
| `prag` | 語用 feature 與規則，讀取已完成的 Syn／Sem。 |
| `phon` | 儲存 UR／深層模板、realization 與音韻規則；不是最終表層的持久欄位。 |
| `feature:` | Syn／Sem／Prag 可宣告 enum domain、固定值與 `=>` 規則；phon 不支援此 typed-feature 宣告。自造欄位走 feature，Def 受 P71 封閉清單約束。 |
| optional | feature／slot／role 的 `?` 一律住宣告處。可見且必要的 feature 讀到缺值時是 Error；不能藉 Else 掩蓋。bundle 的例外關係待確認。 |
| slot constraint | `[Trait]` 限定 filler 分類，`[*]` 接受任意 Sign，尾綴 `?` 容許未提供。 |
| SlotMap | preserve／rename／autofill／internalize／optional；改的是構式介面與填充安排。 |
| role binding | `agent = {$slot.subject}` 取得 filler 語意節點；兩個 role 可以綁同一 slot。 |
| `slot_features:` | 給 filler occurrence 注入 Syn enum 約束；同批 RHS 讀 frozen probe、完整驗證後原子提交，不改來源 Sign／token。stored filler 從 effective base、derived filler 從 deep baseline 重跑並重選 realization。 |
| constraints | `equal` 檢查相同 effective enum domain 與 concrete 值；`before`／`adjacent` 檢查 form constituent 的實際排列。未填 operand 暫存，飽和／純 phon 邊界前完成檢查。 |

規則順序為 Syn → Sem → Prag；一般規則只能寫自己的維度。DerivationContext 是必須滿足的約束，不能當高優先級覆寫值。

### 3.2 FP 引用、插值、application

| 寫法／機制 | 預期行為 |
|---|---|
| `$self.syn.number` | 引用自己的欄位；引用本身不代表呼叫或嵌入。 |
| `$slot.subject.syn.number` | 引用 filler snapshot 的欄位；不能回寫 filler。 |
| `$slot.subject == [Nominal]` | 分類判斷；不能以無欄位的 `.phon` 代替分類測試。 |
| `{$slot.subject}` | 求值並在當前位置嵌入所需型別；phon 與 sem role 的消費型別不同。 |
| `Wrapper({$self})` | 把目前 Sign 向外傳給另一構式，合法；自己的 phon 模板／role 不可嵌入 `{$self}`。 |
| `Form()` | 零 slot 時回傳原 Sign；仍有 required slot 時回傳 partial Sign。 |
| `Form(value: {$slot.item})` | 具名填參數；多參數必須具名，單參數可用位置 shorthand。實測 canonical 使用 `:`；舊 `=` 仍接受並正規化。 |
| 巢狀 application | 實參可以再是 Sign／Paradigm application；先保持完整 Sign 型別，不能只傳裸 phon 字串冒充 Sign。 |
| partial application | 保留 residual parameters、constraints、分類、角色與 provenance；續填產生新值，原值不變，deep SignId 保持。 |
| 飽和邊界 | 要求 concrete scalar、飽和 token 或 pure phon input 時，不可還有必要自由變數。 |
| cycle | 自我／巢狀 application cycle 應被拒絕，不默默無限遞迴。 |
| phon projection | `/{Form(...).phon.ret}/` 先求完整 Sign 再取 phon 材料；不是承諾完成外層一般音變的最終 surface。 |

P84–P92 要求主體顯式，禁止舊 `{subject}`、`before(subject, object)` 等裸引用；
一般 `{…}` 插值只帶主體、不帶維度／欄位。V2 另外保留 application projection expression，
其與「括號只允許主體」文字上的例外需要明文統一，不能由這份導覽刪掉任一契約。

### 3.3 分支與實現

| 機制 | 選擇與結果 |
|---|---|
| `case` | 來源序 first-match，fallback 為 `base`；Error 不進 fallback。一般空白 base 保留既有基底。 |
| SignContext | 可回傳完整 application，或匿名片段；匿名片段合併後仍是原 Sign，不配新 SignId，從 deep baseline 重算。 |
| 維度 context | 限制可合併內容的維度；feature case 回傳其 domain 的值，role case 回傳符合角色契約的 binding。 |
| bundle case | 宣告有序 feature 欄，再寫值列；非 `_` 欄全為 AND，`_` 不讀該欄。列命中後結果錯誤即中止，不回溯。 |
| `when` | 所有 guard 讀同一合併前 snapshot；全數判定後才按來源序累加片段。任一 guard Error 在 merge 前中止；`else` 只在零命中時用。不能回傳完整 application。 |
| realization 的預期職責 | 收縮到音段變換規則，條件寫在範疇／feature 上；可派生屈折由此計算。補充形成員選擇移交 Paradigm，槽排列由 Sign 構式模板承擔。 |
| realization 的過渡期表面 | 仍接受 `(base, rules)`：base 預設深層模板、rules 預設空，也仍容許模板替換。文件明示模板分支為尚未遷移的語序與詞位內 allomorph 保留，不代表終局繼續承擔這些職責。trait 仍不可展開進 phon，phon 的累加 when 仍排除。 |
| 音韻順序 | realization 分支規則逐構式在 slot 展開後執行，內層實現結果供外層使用；一般 `@stage` 音變在末端 Tshiatūn pipeline 執行。不能將這兩種順序混為同一種循環。 |
| 邊界 | 模板空白建立詞界、`+` 建立詞幹域接縫；不根據 slot 自動推斷接縫。`+` 會影響分段及 stage 執行域，也可留在輸出表層註記。 |

構式競爭是另外的消費 API：列出相容候選，零候選／多候選有明確結果或錯誤；不靠 package priority 偷選。
只有明示 selector 或帶 seed 的 entrenchment 抽樣才能決定多候選。這不是 Paradigm 的 first-match。

依據：[FP V2](../specifications/共時lang_FP_expression_typed_case_constraint_v2.md)、[case／when V3](../specifications/case_when與context_fragment_v2.md)、[引用 P84–P92](../architecture/架構修補13_引用與插值語法統一_v0.1.md)、[P75](../specifications/feature缺席語意與optional標記_v1.0.md)、[roles 與 realization](../specifications/sem_roles_self_phon_realization_v1.md)、[realization 新契約](../implementation/realization收縮與規則分支_v0.1.md)。

## 4. Paradigm：水平成員選擇

```lang
paradigm BE:
    case [syn.tense, syn.person, syn.number]:
        [present, first, singular]: am()
        [present, third, singular]: is()
        [present, _, _]: are()
        base: be()
```

| 功能 | 預期行為 |
|---|---|
| body | 固定一個 bundle case；沒有 belongs、when 或匿名 fragment。 |
| 成員 | 每列直接回傳 Sign application；不可回傳 `$self` 或直接以另一 Paradigm 作成員。 |
| 共同契約 | 成員 match-feature domain 相同；分支預先套參後，residual parameter interface 必須完全相同。 |
| 選擇 | 固定來源序 first-match；遮蔽後列發 warning；沒有 best-match、backtracking 或隱式機率。 |
| fallback | 必須有最後一列且非空的 `base: member()`；不可使用一般 case 的空白 identity fallback。 |
| 求值結果 | 被選 Sign 的完整值與 SignId；不建立 synthetic Sign。ParadigmId 保留在選擇 trace。 |
| 呼叫 | `BE()` 選成員；帶參數的 callable 將參數轉送給選中成員，亦可回 partial member。 |
| deferred autofill | `map copula autofill BE()`：先放顯式 fillers，計算 consumer Syn／Sem／Prag probe，再凍結一次 bundle。所有 autofill 獨立讀此 probe，全部成功才原子提交，之後跑正式 pipeline。 |
| override | caller 顯式提供同一 slot 時，優先使用顯式 filler。autofill 是預設。 |
| 失敗 | 已選成員參數、constraint 或執行錯誤直接報錯；autofill 成員仍有 required residual 亦失敗，不改選下一列。 |
| catalog／持久化 | 有獨立 export kind、Query catalog、stable identity 與儲存物件；lexicon 只列 Sign。關係變更的 diff 不冒充成員 phon leaf 變更。 |

### 4.1 從 realization 移出的職責

| 原先塞在 realization 的工作 | 預期歸屬 | 文件記錄的狀態 |
|---|---|---|
| 依 agreement 決定 copula／auxiliary 填什麼 | Paradigm 選成員，consumer 用 deferred autofill 填槽 | BE／DO 已完成；`is`／`does` 為獨立 stored Sign，不再硬編常量。 |
| 補充形／水平異形關係 | Paradigm 明列 Sign application，保留成員身分 | V3 已定；關係與成員分開儲存。 |
| 槽的位置、語序／倒裝 | Sign 構式與深層模板 | 語序交替拆獨立構式仍待遷移；文件未明定所有語序選擇都必須經 Paradigm。 |
| 可派生屈折、ablaut、加綴等音段計算 | realization 規則 | 保留的核心職責；不必把每個可生成表層都存成成員。 |
| `she`／`her` 這類詞位內模板替換 | 獨立 Sign，由 Paradigm 選擇 | 2026-09-12 擁有者已確認；已回填 D5，英文庫待遷移。 |

Paradigm 不限於零參詞條：成員可以是留下共同 residual slots 的 Sign application，
因此能選有參數的形式，再把參數轉送給所選成員。它承擔選哪個 Sign 的工作；
所選 Sign 的四維內容、組合與可派生音段變化仍由 Sign／realization 執行。

依據：[Paradigm V3](../specifications/Paradigm與SignApplication_V3.md)。

## 5. 後續文件更新入口

本文保留 2026-09-12 的主幹對照；後續規範的版本與覆寫關係只在[文件地圖](../README.md#decisions)維護，
已修復項目與實作缺口只在[共時待辦](../implementation/待辦清冊_P72-P96_v0.1.md)維護。

## 6. 待確認事項的追蹤

原列 trait 內容通道、Q4／Q6、Stored projection、缺值政策與各 slot 的 Paradigm context，
統一追蹤於[共時待辦](../implementation/待辦清冊_P72-P96_v0.1.md)。
不在歷史對照另留一份會持續過期的待裁定清單。
