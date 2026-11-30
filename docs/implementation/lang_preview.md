# Source preview contract

`conlang preview FILE.lang --sign NAME [--slot SLOT=SIGN]... [--context DIM.FEATURE=VALUE]... [--compare BEFORE.lang] [--trace]`

## Engine profile and scope

- Representations: Language / compiled ontology, four-dimensional Sign occurrences, semantic role trees and scalar features.
- Mechanism: fresh source compilation followed by complete synchronous derivation; not a historical transition or population update.
- Execution: preserve existing context, slot constraints, Syn→Sem→Prag, Sign cases, realization and Tshiatūn phonology semantics. No new rule selection logic in the presentation layer.
- Identity: lexical occurrence retains the deep SignId; input Language remains immutable. No surfaces are persisted.
- Determinism: fixed explicit target, fillers and context; no sampling. Compare paths sorted, semantic IDs not compared across independent source imports.
- Trace: expose engine-provided rule, branch, Paradigm and occurrence records. Grouped trace does not claim a global temporal order. Phon step names are displayed, not reconstructed intermediate surfaces.
- Public surfaces: app `preview` service and real CLI executable. Reads plain `.lang` using the existing parser/compiler and embedded default packages. Explicit --project uses the existing offline project resolver, without creating a graph store. No new file schema.
- Deferred: desktop UI, watch mode, saved preview requests, cross-command partial persistence and full-language equivalence.

## Behavior and evidence

`source → Language::parse → compile_system → derive_with_context → PreviewResult → CLI rendering`

The app keeps the full `SystemDerivation` and projects stable readable observation paths for surface, phon/syn/prag fields, categories, recursive semantic roles, senses and edges. Comparing two files reruns exactly the same invocation against each. Missing comparison input or failed baseline fails the command; it is not interpreted as an empty baseline. Zero observed changes means only this invocation's observed fields agree.

The complete `derive_with_context` API now supports a slotless lexical occurrence using the same token pipeline as a construction. The legacy construction-only `apply_with` / `resume_with` contracts remain unchanged. Unknown fillers still fail validation. No synthetic wrapper Sign is inserted into the user's language.

The host CLI allocates a 16 MiB worker stack for preview because the recursive engine overflows the default Windows debug executable stack. This is a host stack budget, not a claim of unbounded recursion safety or a change to engine recursion semantics. Debug and release use the same path.

Regression evidence is in `crates/cli/tests/preview.rs` (real subprocesses, source edits, arbitrary renaming, context alternation, semantic-only comparison, identical comparison, Paradigm selection, invalid input and nonzero exit) and `crates/language/tests/lexical_derivation.rs` (lexical feature/realization execution, source identity and immutability, repeatability and legacy API boundary).

```text
cargo test -p conlang-cli --test preview
cargo test -p conlang-language --test lexical_derivation
cargo test --workspace --locked
```

<a id="limitations"></a>
## 本工作目錄的已知限制

以下為 `sign-core-engine` 在 2026-10-01 的實測，未併入相鄰工作樹的修正：

- **觀察路徑（2026-10-28 修正）**：同一維度前綴只輸出一次，例如 syn.number、slot.item.syn.number。
- **診斷輸出（2026-12-01 修正）**：不加 `--trace` 時，非錯誤 compilation／derivation diagnostics
  依代碼彙總為「有 N 則非錯誤診斷」；錯誤仍逐條列出，加 `--trace` 時全部逐條列出。
- **Sign body 的 stored 結果**：零槽分支直接回傳 `cat()` 之類 Stored 值時，完整推導仍可能報
  `a saturated construction must evaluate to an applied Sign`。教學改用已套用的構式分支。
- **無槽的 fragment 分支**：無槽 Sign 的維度 `when` fragment 經完整推導仍可能報
  `has no slots (not a construction)`。教學以帶槽構式驗證 when，不宣稱全部 lexical 分支皆可用。

上述結果與 CLI 操作驗證見[本次審核紀錄](../verification/專案文件審核_2026-10-01.md)。
既有零參 `.phon.ret` 的 Stored 限制仍由[共時待辦 G2](待辦清冊_P72-P96_v0.1.md)追蹤；
它與這裡的 Sign body／fragment 推導路徑不同。

## Authoring inspection and package entry points (2026-10-28)

--inventory renders compiled inventory count and class members in sorted class-name order.
--paradigm calls evaluate_paradigm; --sign with --inspect calls evaluate_sign_expression.
--application parses a user expression and calls evaluate_application against the selected Sign environment.
--slot on inspection applies named arguments with apply_arguments. The report explicitly omits a final surface: selection and saturation are not realization.
--project DIRECTORY resolves project.toml, vendored packages and existing locks through GraphStore::resolve_authoring_packages. It neither initializes a store nor creates/updates locks. A missing configuration, private reference or invalid lock fails rather than falling back to standalone compilation. Comparison uses the same project environment for both source files.
The app's compile_preview_language and preview_system keep compilation and observation shared with the original source API. No source concatenation or teaching-specific names are used.
