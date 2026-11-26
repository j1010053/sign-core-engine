# 共時 `.lang`：FP expression 與 constraint network

> 檔名保留 v2 供既有引用；分支與 callable 的後續契約以 [V3 規格](Paradigm與SignApplication_V3.md)為準。

`<SynContext>`／`<SemContext>`／`<PragContext>` 與累加式 `when:` 的補充規格見
[`case_when與context_fragment_v2.md`](case_when與context_fragment_v2.md)。

## 1. Engine profile

本引擎是 identity-bearing construction grammar。詞彙 Sign、抽象 construction 與具體 construction 都是同一種四維 `Sign`；`phon+syn` 是 form pole，`sem+prag` 是 meaning/function pole。`slots:` 是 Sign 函數的 typed parameters，不是另外一種 implementation fragment。

```text
stored Sign / deep construction
→ bind named slot parameters
→ 同一 SignValue 的未飽和狀態（若仍有 required free variables）
→ validate equal/before/adjacent
→ Syn → Sem → Prag rules
→ typed case / phon realization
→ pure phon input → Tshiatūn phonology → surface
```

來源 Sign、已產生 token 與 library overlay 均不可變。每次 application 產生新的
provenance；部分套用不建立另一種實體，再次填參數時從同一 Sign value 保存的 baseline
重播 immutable fillers，原值保持不變。

## 2. 來源與身分格式

現行 `.lang` 不接受 `schema conlang.lang/v2` 標頭；直接使用 FP、`case`、`when` 與 constraints。
舊 V1 reader／migration API 已移除，identity sidecar 只接受 v2。格式證據見
[fp_v2](../../crates/language/tests/fp_v2.rs)與[identity_sidecar](../../crates/language/tests/identity_sidecar.rs)。
replay 的 digest 與來源身分契約統一見 [Step 14](../verification/Step14_ChangeSetInterpreter_封板_v1.md)，
不沿用本檔初稿的「replay 僅為 preview」限制。

## 3. Slots 是 Sign parameters

```lang
sign Pairing:
    syn:
        slots:
            first [Piece]
            second [Piece]
    phon:
        /{$slot.first} {$slot.second}/
```

canonical application 使用 `name: value` 具名參數；舊 `=` 可讀但會正規化。一個參數時可用位置 shorthand：

```lang
Pairing(first: {$self})
en_3sg({$self})
```

application 的值永遠是完整四維 `SignValue`。缺少 `second` 時，第一式仍回傳同一種
Sign value，只是 `has_free_variables() == true`；它保留 residual parameters、constraints、
categories、semantic roles、identity 與 provenance。Rust 端以
`CompiledSystem::apply_arguments(&value, arguments)` 填入剩餘參數；原 value 不變，結果的
`sign_id()` 仍指同一 deep construction。只有要求 concrete scalar、飽和 token 或 pure
phon input 時才拒絕尚未填入的自由變數。

## 4. Context-typed case

現行 `case`／`when`、context type、fragment、base、命中後錯誤、巢狀分支與 frozen guard
統一由 [V3 case／when 規格](case_when與context_fragment_v2.md)定義。
本檔不另維護舊版分支規格與模板範例。

FP 表示保留以下身分邊界：匿名 fragment 合併不配發新 SignId；
完整 Sign application 回傳 SignValue。實際 Stored／Applied 推導缺口
見[共時待辦](../implementation/待辦清冊_P72-P96_v0.1.md)及[預覽邊界](../implementation/lang_preview.md#limitations)。

## 5. Binary constraint network

```lang
constraints:
    equal($slot.subject.syn.number, $slot.predicate.syn.number)
    before($slot.subject, $slot.predicate)
    before($slot.predicate, $slot.object)
    adjacent($slot.subject, $slot.predicate)
```

- `equal` 要求兩端是相同 effective enum domain；值均 concrete 時必須相等。V1 `unify(a,b)` lowering 到相同 predicate。
- `before` 與 `adjacent` 只接受 construction form constituents，並檢查 phon template 的實際線性化。
- 未填 operand 的 constraint 保存在同一未飽和 Sign value；飽和或進入 pure phon
  boundary 前完成檢查。
- `before` cycle、unknown slot、domain mismatch、value conflict 與 template order conflict 都是 coded error。

package／inheritance priority 只解決 source declaration 衝突，不用來暗中阻擋 runtime construction。

## 6. Construction competition

`CompiledSystem::derive_candidates(category, fillers, mapping, context)` 以不產生 surface 的完整
context／rule／feature／role／Sign-case pipeline 驗證所有候選，回傳 category、slot signature
與 constraints 相容者並依 stable `SignId` 排序；grammar Error 不得被當成普通 miss 吞掉。
`derive_category` 遇零候選回 `NO_MATCHING_CONSTRUCTION`，遇多候選回
`AMBIGUOUS_CONSTRUCTION`。

選擇必須明示：deterministic selector 由 caller 提供 candidate `SignId`；`SampleEntrenchment { seed }` 才依非負有限 entrenchment 抽樣，0 不參與。trace 保存 seed、stable order、weights 與 selected ID；未指定 selector 時不以 priority 或 entrenchment 偷選。

## 7. Requirement-to-evidence

| Requirement | Runtime evidence |
|---|---|
| 無 schema 標頭／舊標頭拒絕 | `fp_v2::case_syntax_parses_without_any_schema_header` 與舊標頭反例 |
| Sign application 回傳完整 Sign | `fp_v2::sign_application_returns_a_full_typed_sign` |
| 未飽和 Sign 可續填且 immutable | `fp_v2::unsaturated_sign_can_receive_arguments_without_becoming_another_entity` |
| typed case default／type boundary | round-trip、舊標頭拒絕、sign/phon runtime tests |
| SignContext fragment 合併且不產生新 Sign | `fp_v2::sign_context_case_merges_anonymous_trait_fragment_into_the_same_sign` |
| trait 只可展開到 SignContext | `fp_v2::trait_expansion_is_closed_to_sign_context` |
| feature／role typed case | `fp_v2.rs` 的 enum-domain、role-slot 與 default/error 反例 |
| 巢狀 typed case 與 trace | `fp_v2::nested_cases_round_trip_and_execute_in_feature_role_and_phon_positions`、`nested_sign_case_returns_the_inner_sign_expression` |
| branch `belongs` 完整 trait contract | `fp_v2::sign_case_membership_materializes_the_complete_trait_contract` |
| projection 先求完整 Sign | `fp_v2::phon_projection_evaluates_the_full_sign_before_extracting_phon` |
| 巢狀 application 參與解析與 cycle graph | `fp_v2::nested_applications_participate_in_static_resolution_and_cycle_checks` |
| equal/order constraints | `fp_v2::binary_constraints_execute_at_application` 與八個 `std/cxg` recipe E2E |
| competition 不暗選 | `fp_v2::competition_returns_all_candidates_and_samples_deterministically` |
| entrenchment 極大有限權重仍維持比例／決定性 | `fp_v2::entrenchment_sampling_normalizes_finite_weights_before_they_overflow` |
| candidate 完整求值／零候選／命中後不回退 | `runtime_sealing.rs` 的 candidate 與 hard-constraint 反例 |
| Stored `$self` 不重播規則且保留 deep/source provenance | `runtime_sealing.rs` 的 inherited-rule 與 contextual source-baseline 反例 |
| identity v2 持久化／舊版拒絕 | `identity_sidecar.rs` |
| expression identity 可由四原語定址 | `identity_sidecar.rs` 與 `primitive_edits.rs` 的 Application／Case／CaseBranch／Constraint 反例；匿名 fragment 的 items／Refs 另由 `anonymous_sign_context_fragment_items_keep_stable_identity_and_refs` 固定 |
| English abstract/concrete migration | English count、case、copula、do-support 與 12-construction E2E |

## 8. 鎖定邊界

V2 沒有 arbitrary cross-dimension assignment、conditional optional slot、可自行註冊的
context/fragment type、n-ary order primitive、automatic competition blocking 或隱式 stochastic choice。
feature RHS 與 role binding 的 `case` 已使用同一 expected-type checker：feature arm 必須回傳
該 enum domain 的 value，role arm 必須回傳符合 role contract 的 slot reference；Sign body
接受完整 Sign 或 SignContext fragment，phon realization 只接受 PhonContext。所有
expression position 共用同一 typed IR，
不得另加字串後門。
