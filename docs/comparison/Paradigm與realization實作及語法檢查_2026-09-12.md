# Paradigm／realization 實作與作者語法檢查

> **歷史盤點**：下文保留檔名日期的觀察。後續修復與未結清項目只在[共時待辦 §4](../implementation/待辦清冊_P72-P96_v0.1.md)維護，勿將原反例或「待裁」直接當現況。





> 2026-09-12。依現有程式、現有測試與四個新增最小反例整理。
> 擁有者已確認 `she/her` 移為 Paradigm 的獨立 Sign 成員；本輪只回填裁定、檢查及新增現況測試，未遷移語料或修改 runtime。

## 結論

Paradigm 核心已可用，但尚未完成替代 realization 選詞的所有使用情境。
realization 的規則執行已有主路徑，尚未收縮成只剩規則，而且在不同 filler 路徑有能力落差。
目前最大的作者問題是「看似相同的寫法或同一 Sign，因求值位置不同而得到不同待遇」。

引擎概況：四維、帶身分的 construction grammar；trait 靜態展開／分類、Sign immutable application、
Paradigm bundle first-match。一般規則 Syn→Sem→Prag；deferred autofill 使用 frozen consumer probe；
realization 後接 Tshiatūn 音韻。選擇預設決定性，另有明示 seeded competition API。
SignId、ParadigmId、source NodeId 與 runtime provenance 分開；source 經 sidecar、`.chg` 與 snapshot 持久化。
本次不檢查歷時動力學、外部匯入器或完整桌面互動。

## 1. 實作盤點

| 功能 | 狀態與證據 |
|---|---|
| Paradigm parse／dump／validation | 已有：final 非空 base、成員 Sign、feature domain、residual interface、pattern 相容性、遮蔽 warning。`system.rs::validate_paradigms`；`paradigm_v3` 12 案通過。 |
| 選擇與身分 | 已有：來源序 first-match；選中後直接執行並傳播錯誤；結果保留成員 SignId，trace 同時保留 ParadigmId。`apply_paradigm_application`。 |
| partial／參數轉送 | 已有共同 residual slots、具名／單參數 shorthand 與續填；未飽和值不變地保留 deep 身分。 |
| deferred autofill | 已有：顯式 filler 優先，Syn／Sem／Prag probe 後凍結，所有 pending call 共用 probe，完成後重建並正式執行。`resolve_deferred_autofills`。 |
| Query／持久化／replay | 已有獨立 catalog、object、stable identity 與 member application 更新 replay；本輪各選相關案例重跑。 |
| 桌面消費 | Query 有 catalog，但本輪搜尋未找到專用 Paradigm catalog UI／CLI 命令接線；app 主要辨識節點種類與 structural diff。不能把 engine 可用宣稱為完整 GUI 編輯體驗。 |
| 英文庫遷移 | 只有 `EnglishBE`／`EnglishDO`，四個 consumer 使用 autofill。實際表僅處理 `third_singular` 與 base，不是教學 am/is/are/be 的完整表。 |
| she/her | 尚未遷移；`sign she` 內仍按 nominative／accusative 回 `/she/`／`/her/`，沒有獨立 `sign her`。已與本次新裁定不符。 |
| realization 主路徑 | 模板／純規則／模板＋規則均仍接受；`evaluate_phon_case` 展開後跑 branch rules，可觀察 `REALIZATION_RULES_INERT`；不是「已只剩規則」。 |
| filler／occurrence | `construction.rs` 的 stored 與 occurrence 路徑明確拒絕分支 rules，並要求 direct phon template 結果；這是現存限制，不是純文件落差。 |
| phon projection | 主 runtime 能執行巢狀 application，但要求結果為 Applied Sign；零參 Stored Sign 被拒絕。Paradigm 選到 stored 成員亦受同一判斷限制。 |

檔案入口：[system.rs](../../crates/language/src/system.rs)、[construction.rs](../../crates/language/src/construction.rs)、[英文庫](../../crates/language/lib/natural/en-standard/code/grammar.lang)、[Query catalog](../../crates/query/src/paradigm.rs)。

## 2. 從作者的工作順序檢查

### A. 宣告共用分類與特徵

`belongs T` 與 `T[n]` 的概念分工可以成立，但教學必須說清楚：`T[n]` 控制位置，不能任選塊的子集。
目前只寫兩塊中的 `T[0]` 會編譯失敗，補 `T[1]` 才通過。既有 `compile_passes` 也釘住此限制。
此外，`belongs` 無 mount 仍有投影供給內容並發 warning；不可宣稱兩階段內容通道已切換完成。
套件 trait mount 的外部查找已存在於 `compile.rs::find_trait`，舊提案所寫完全無法查 std 已不再是準確現況。

參數化 trait 與 Sign slots 可以清楚區分：前者編譯期填「類別」，後者求值時填「Sign 值」。
泛型與 global 相關 27 案通過；不應再把這兩類參數混寫成一種 partial application。

### B. 建立異形表

`paradigm P: case [syn.feature]:` 的表格形狀清楚；成員另存 Sign，選擇保留身分，符合本次收縮方向。
但作者必須知道三件事：

1. 表頭是 **caller／consumer 的選擇 context**，不是從尚未選出的 member 猜條件。
2. `P(stem: …)` 傳的是 member slots，並不是為 `syn.case` 等 feature 傳值的 named arguments。
3. base 是必選 fallback，缺值或未收斂的多值也會走向 fallback；不能直覺地認為必要 feature 缺值必報錯。

成員必須有相同 match domain 與 residual interface，可藉共用 trait 避免重複宣告。
一般 `case` 的空白 base 是保留原值，Paradigm 空白 base 卻非法：差異有型別上的理由，教學應並排解釋。

### C. 把 Paradigm 放進句子

BE／DO 的 agreement 情境已通：subject 提供 feature，consumer 規則算 bundle，autofill 選成員。
但 she/her 移交 Paradigm 不是單純搬兩列字串：

```text
同一句：subject 需要 nominative，object 需要 accusative
目前：所有 autofill 都讀同一個 consumer probe
需要補明：每個 slot 如何把自己的 case 要求交給自己的 Paradigm 選擇
```

`slot_features: subject.case = nominative` 是向 filler occurrence 注入約束；
現有 autofill 選擇並沒有為每一 slot 建立獨立 bundle，也不會因顯式 filler 是 `she` 就自動尋找其 Paradigm。
顯式 filler 反而覆蓋 autofill。因此不能承諾「把 she/her 存成兩個 Sign 後，所有原有句子自然繼續選對」。
需要明定 slot 選擇 context／呼叫方式，再遷移；這個缺口不應用 realization 模板選詞繞過。

### D. 求值與讀音

已確認三個可重現落差：

| 作者操作 | 現在的行為 | 影響 |
|---|---|---|
| 同一帶規則 Sign 直接 derive，再作 stored filler | 前者 `/a/ → e`，後者 `cannot carry rules` | 可組合性不一致；應統一保留的音段規則能力，不必恢復選詞功能。 |
| `/ {atom().phon.ret} /`（實際測試無外加空格） | compile 通過，runtime 報 `phon projection did not produce an applied Sign` | 零參呼叫明明合法且保留 Stored 身分，projection 卻只接受 Applied；也妨礙讀取 Paradigm 的 stored 成員。 |
| 必要 number 缺值；bundle `[sg]` 改成 guard `$self.syn.number == sg` | bundle fallback；guard Error | 作者只換條件寫法，錯誤處理就改變。現況已驗證，統一方向仍待裁。 |

新增測試：[authoring_contract_audit.rs](../../crates/language/tests/authoring_contract_audit.rs)。
這些是現況反例測試，通過表示成功重現限制，不表示認可限制為最終規格。
直接 derive 的反例使用有 optional slot 的合法構式；零 slot Sign 的 `derive` 本身另會報 NotAConstruction，
而 `name()` 可回 Stored Sign。公開求值入口仍有「Sign callable 統一、完整 surface derive 未統一」的差異。

### E. 符號一致性

| 記法 | 檢查結果 |
|---|---|
| `=`／`=>` | 宣告／固定值與計算規則可區分；feature domain、value、rule 應一起教。 |
| application 的 `:` | 已是 canonical；legacy `=` 正規化，6 案通過，不需再問擁有者。 |
| `$`／`{}` | 引用與求值嵌入分工可保留；但 application projection 是另一種 expression，不能只用「括號內永遠是 Subject」概括。 |
| bundle 無 `$self` | 表頭是限定的 feature 清單；與一般引用主體必須顯式是不同文法位置，應明示例外。 |
| `?`／`_` | `?` 表示宣告可缺值，`_` 表示該列不讀欄位；意義應分開。bundle 目前還額外容忍未標 `?` 的缺值。 |
| `+`／空白 | 明示詞幹域／詞界，不自動根據 slot 加邊界；可表達非串接形態，已有正反例通過。 |
| schema 標頭 | 實測現在拒絕舊 `schema conlang.lang/v2`；README 的「接受並忽略」落後於程式與測試。 |

## 3. 處理順序建議

1. 先定義每個 slot 如何向 Paradigm 提供選擇 feature（尤其 subject／object 的不同格位）。
2. 遷移 she/her 成員與 consumer，並用同句不同格位、顯式 filler、partial application 驗收。
3. 統一保留的 realization 規則與 projection 在 Stored／Applied／occurrence 的能力。
4. 統一 bundle 與 guard 的缺值政策；或明文裁為例外並給出診斷。
5. 再逐步移除舊模板選詞能力，更新教學、標頭與 trait mount 說明；不先刪語法再留下無法表達的 consumer。

## 4. 驗證紀錄

以下共 **163 個不同測試通過、0 failed、0 ignored**；兩項篩選測試另有 42 個未執行案例。
非全 workspace、非 GUI E2E，未驗證所有 package／merge／應用入口。
新增反例初次執行曾因測試 fixture 的 `==` 縮排與零槽 derive 入口不符而失敗；
修正為合法縮排與 optional-slot 構式後，四個現況反例全數通過。沒有改 runtime 來讓反例變綠。

```powershell
cargo test -p conlang-language --test paradigm_v3 --test bundle_match --test application_named_arguments --test realization_rule_branch --test realization_diagnostics --test realization_hand_written_seam --test realization_rule_identity --test sem_roles_realization --test reference_surface --test tutorial_examples --test library_cxg_english
# 87 passed
cargo test -p conlang-language --test global_trait_v3 --test p76_parameterized_trait --test fp_v2 --test compile_passes
# 68 passed
cargo test -p conlang-language --test authoring_contract_audit
# 4 passed：現況反例，不代表缺口修復
cargo test -p conlang-query --test paradigms
# 1 passed
cargo test -p conlang-persistence --test store_roundtrip paradigm
# 2 passed / 12 filtered
cargo test -p conlang-changeset --test reconstruct_roundtrip paradigm
# 1 passed / 30 filtered
```

最強證據包括：成員 SignId 與 ParadigmId 的 trace 斷言、sidecar round-trip、內容定址 snapshot、
member link reconstruct／dump／parse／replay，以及英文庫公開 runtime 的表層與格位測試。
本輪只作文件及現況測試變更，未宣告收縮或遷移完成。
