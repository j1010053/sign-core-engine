//! Debug this module with `CONLANG_LOG=language::system::validation=debug`; logs go to the host subscriber.
//! Source and compiled-grammar validation, preserving diagnostic order.
//! Schema and expression checks live in focused child modules.

mod expressions;
mod parts;
mod schemas;
pub(super) use expressions::validate_fp_expressions;
pub(super) use schemas::validate_typed_schemas;

use super::{paradigm_parameters, validate_paradigms};
use crate::construction::{SlotMap, SlotMapOp};
use crate::diagnostic::{Diagnostic, DiagnosticSource, Severity, SourceLocation, ValidationReport};
use crate::library::{LibraryId, LibrarySpec, ResolvedPackages};
use crate::ontology::OntologyRegistry;
use crate::path::parse_path;
use crate::{
    codegen, construction, library, reference, synchronic, Dim, Expression, Language, SignDef,
    SignItem, SignLifecycle, SignProvenance,
};
use std::collections::{BTreeMap, BTreeSet};
use std::str::FromStr;

fn path_dimension(path: &str) -> Option<Dim> {
    let head = path.split_once('.').map(|(head, _)| head).unwrap_or(path);
    Dim::parse(head)
}

/// 引擎自有的 `Def` 路徑(P71 §4.2)——引擎自己讀的那幾條。
const ENGINE_DEF_PATHS: &[&str] = &["phon", "phon.realization"];

/// 套件座標的合法**前綴**(P71 §4.2:Phase 1 硬編;Phase 2 改為套件自行宣告,見 §5 ④)。
///
/// 命中規則:路徑等於該字串,或以 `<字串>.` 起頭。內容取自 `crates/language/lib`
/// 下 std/natural 套件**實際使用**的座標(A4 重新量測,見規格 §7.5),
/// 不是憑印象列的——漏一條就會讓套件自己編不過。
const PACKAGE_DEF_PREFIXES: &[&str] = &[
    "prag.clause-type",
    "prag.evidence",
    "prag.identifiability",
    "prag.illocution",
    "prag.information-structure",
    "prag.perspective",
    "prag.reference",
    "sem.aspect",
    "sem.causation",
    "sem.event",
    "sem.number",
    "sem.person",
    "sem.polarity",
    "sem.possession",
    "sem.predication",
    "sem.quantification",
    "sem.reference",
    // `sem.roles` 同時是引擎自有(內部 context 標籤)與套件座標(`sem.roles.beneficiary`)。
    "sem.roles",
    "sem.time",
    "syn.adposition",
    "syn.alignment",
    "syn.argument",
    "syn.complex-predicate",
    "syn.determination",
    "syn.evidential",
    "syn.interrogative",
    "syn.negation",
    "syn.number",
    "syn.numeral",
    "syn.possession",
    "syn.predication",
    "syn.pronoun",
    "syn.tam",
    "syn.typology",
    "syn.valency",
    "syn.voice",
    "syn.word-order",
];

/// P71 R1 + §7 A1:路徑是否在封閉清單上。**`Def` 與 synchronic rule 目標共用**
/// ——否則關了前門(Def)還留著側門(規則目標),而規則寫的是同一個路徑空間。
pub(crate) fn def_path_allowed(path: &str) -> bool {
    ENGINE_DEF_PATHS.contains(&path)
        || PACKAGE_DEF_PREFIXES.iter().any(|prefix| {
            path == *prefix
                || path
                    .strip_prefix(prefix)
                    .is_some_and(|rest| rest.starts_with('.'))
        })
}

/// 一個(已 `effective_sign` 解析過的)sign 上可見的 typed feature 名。
/// P71 增修 D 的讀取白名單第二半;主體是 `$self` 時用它。
fn visible_features(effective: &SignDef) -> BTreeSet<(Dim, String)> {
    effective
        .items
        .iter()
        .filter_map(|item| match item {
            SignItem::FeatureDecl(feature) => Some((feature.dim, feature.name.clone())),
            _ => None,
        })
        .collect()
}

/// 全語言(含 registry 帶進來的套件節點)宣告過的 typed feature 名。
///
/// `$slot.NAME` 的主體是 filler,靜態未知——`[*]` 槽可填任何 sign,具名約束的
/// filler 也能自帶本地 feature,故不能用槽的約束範疇去收窄。取全域集合是**不會
/// 誤擋**的最強上界:全語言沒有任何一處宣告過的名字,沒有任何 filler 能有它。
fn language_wide_features(
    language: &Language,
    registry: &OntologyRegistry,
) -> BTreeSet<(Dim, String)> {
    let mut features = BTreeSet::new();
    let mut absorb = |items: &[SignItem]| {
        for item in items {
            if let SignItem::FeatureDecl(feature) = item {
                features.insert((feature.dim, feature.name.clone()));
            }
        }
    };
    for sign in &language.signs {
        absorb(&sign.items);
    }
    for trait_def in &language.traits {
        for block in &trait_def.blocks {
            absorb(&block.items);
        }
    }
    for name in registry.names() {
        if let Some(node) = registry.node(name) {
            absorb(&node.items);
        }
    }
    features
}

/// P71 增修 D:guard **讀**到清單外路徑時的指路訊息。與 `closed_list_hint` 分開,
/// 因為讀取端的白名單多一半(可見的 typed feature),訊息若不說出這半,作者會
/// 以為宣告了 feature 也還是不能讀。
pub(crate) fn read_path_hint(path: &str, subject: &str) -> String {
    let dim = path_dimension(path)
        .map(|dim| dim.keyword())
        .unwrap_or("syn");
    format!(
        "guard reads {subject}.{path}, which is neither on the closed list (P71) \
         nor a feature declared on that subject; \
         fields a guard reads must be declared under `{dim}: feature:` with an enum domain"
    )
}

/// 不在清單上時給作者的指路訊息(§4.2:訊息**必須指向 `feature:`**,
/// 否則只看到一句 invalid Definition 而不知正解)。
pub(crate) fn closed_list_hint(path: &str) -> String {
    conlang_observability::trace_entry!("language::system::validation", "closed_list_hint");
    let dim = path_dimension(path)
        .map(|dim| dim.keyword())
        .unwrap_or("syn");
    format!(
        "path {path:?} is not on the closed list (P71); \
         author-defined fields must be declared under `{dim}: feature:` with an enum domain"
    )
}

/// `validate_items` 需要的 sign/trait 局部脈絡。合成一個結構而非再加一個閉包參數,
/// 是為了不讓 130 行的閉包本體因參數表變長而整段重排。
struct ItemContext<'a> {
    slots: &'a [crate::Slot],
    /// P71 增修 D:guard 讀取白名單的第二半。具體 sign 傳自己的有效宣告(嚴查),
    /// trait 傳語言全域集合(`$self` 靜態未知)——理由見
    /// [`synchronic::rule_guard_violations`]。
    subject_features: &'a BTreeSet<(Dim, String)>,
}

/// Build the contract visible while validating a trait body.
///
/// A selected global trait is an implicit, lowest-priority template for every
/// ordinary trait as well as every Sign.  Validation must therefore see its
/// slots and schemas before it checks rules written on a more specific trait.
/// Use the compile expansion view here (rather than ontology projection) so
/// generic substitution and explicit `Name[n]` expansion keep the same
/// semantics as the real compile pipeline.
fn trait_validation_view(
    language: &Language,
    externals: &[&Language],
    registry: &OntologyRegistry,
    trait_name: &str,
) -> SignDef {
    let mut items = Vec::new();
    if let Some(global) = registry
        .global_trait_name()
        .filter(|global| *global != trait_name)
    {
        items.extend(crate::compile::trait_view(language, externals, global).unwrap_or_default());
    }
    items.extend(crate::compile::trait_view(language, externals, trait_name).unwrap_or_default());
    SignDef {
        exported: false,
        id: crate::SignId::synthetic(),
        name: format!("{trait_name}#validation"),
        body: (items).into(),
    }
}

pub(super) fn validate_defs_and_rules(
    language: &Language,
    externals: &[&Language],
    registry: &OntologyRegistry,
    report: &mut ValidationReport,
) {
    conlang_observability::trace_entry!("language::system::validation", "validate_defs_and_rules");
    let filler_features = language_wide_features(language, registry);
    let mut validate_items = |owner: &str,
                              items: &[SignItem],
                              sign_metadata: bool,
                              context: &ItemContext<'_>| {
        let ItemContext {
            slots,
            subject_features,
        } = context;
        let mut slot_feature_targets = BTreeSet::new();
        // 同一個 sign/trait 內重複宣告同名義項 = 撰寫錯誤(繼承層的覆寫走 effective)。
        let mut seen_senses: Vec<&str> = Vec::new();
        for sense in items.iter().filter_map(|item| match item {
            SignItem::Sense(sense) => Some(sense),
            _ => None,
        }) {
            if seen_senses.contains(&sense.name.as_str()) {
                report.push(Diagnostic::new(
                    Severity::Error,
                    "SENSE_DUPLICATE",
                    format!("{owner:?} declares sense {:?} more than once", sense.name),
                ));
            }
            seen_senses.push(&sense.name);
        }
        for item in items {
            match item {
                SignItem::Def(def) => {
                    let valid_meta = sign_metadata
                        && match def.path.as_str() {
                            "entrenchment" => def
                                .value
                                .parse::<f64>()
                                .is_ok_and(|value| value.is_finite() && value >= 0.0),
                            "lexicalized" => matches!(def.value.as_str(), "true" | "false"),
                            "origin" => crate::metadata::parse_origin(&def.value).is_some(),
                            // P54:至少兩個 `sign(x)`,逗號分隔。
                            "components" => crate::metadata::parse_components(&def.value).is_some(),
                            "provenance" => SignProvenance::parse(&def.value).is_some(),
                            "lifecycle" => SignLifecycle::parse(&def.value).is_some(),
                            "source_package" => LibraryId::from_str(&def.value).is_ok(),
                            _ => false,
                        };
                    // P71 §4.2:此處**曾是**開放逃生口——只檢查「長得像 `<dim>.<field>`」,
                    // 欄位名不查、值不查。現改為封閉清單,比照上面的 `valid_meta`。
                    let valid_dim = path_dimension(&def.path).is_some()
                        && (def.path == "phon"
                            || def
                                .path
                                .split_once('.')
                                .is_some_and(|(_, field)| !field.is_empty()))
                        && parse_path(&def.path).is_ok()
                        && def_path_allowed(&def.path);
                    if !valid_meta && !valid_dim {
                        let detail = if path_dimension(&def.path).is_some()
                            && !def_path_allowed(&def.path)
                        {
                            closed_list_hint(&def.path)
                        } else {
                            format!("invalid Definition {} = {}", def.path, def.value)
                        };
                        report.push(
                            Diagnostic::new(
                                Severity::Error,
                                "DEF_INVALID_PATH_OR_VALUE",
                                format!("{owner:?} has {detail}"),
                            )
                            .with_sources(vec![DiagnosticSource {
                                owner: owner.to_owned(),
                                path: Some(def.path.clone()),
                                location: SourceLocation::unknown(),
                            }]),
                        );
                    }
                }
                SignItem::Rule(rule) | SignItem::FeatureRule(rule) if rule.dim != Dim::Phon => {
                    let source = || {
                        vec![DiagnosticSource {
                            owner: owner.to_owned(),
                            path: Some(format!("rule {}", rule.id)),
                            location: rule.source,
                        }]
                    };
                    for error in synchronic::validate_rule(rule, registry, slots) {
                        report.push(
                            Diagnostic::new(
                                Severity::Error,
                                "RULE_INVALID",
                                format!("{owner:?}: {error}"),
                            )
                            .with_sources(source()),
                        );
                    }
                    // P71 §7 A1:目標路徑亦受封閉清單約束。只查**普通規則**——
                    // `FeatureRule` 的出口是 `feature:`,自有兩道既存檢查。
                    if matches!(item, SignItem::Rule(_)) {
                        for error in synchronic::rule_target_violations(rule) {
                            report.push(
                                Diagnostic::new(
                                    Severity::Error,
                                    "RULE_TARGET_NOT_ALLOWED",
                                    format!("{owner:?}: {error}"),
                                )
                                .with_sources(source()),
                            );
                        }
                    }
                    // P71 增修 D:guard 讀的路徑同受約束。**兩種規則都查**——
                    // 上面豁免 `FeatureRule` 的理由只及於它的目標,不及於 guard。
                    for error in
                        synchronic::rule_guard_violations(rule, subject_features, &filler_features)
                    {
                        report.push(
                            Diagnostic::new(
                                Severity::Error,
                                "RULE_GUARD_NOT_ALLOWED",
                                format!("{owner:?}: {error}"),
                            )
                            .with_sources(source()),
                        );
                    }
                    // P71 增修 E:值表達式的讀取同理(理由同上,兩種規則都查)。
                    for error in
                        synchronic::rule_value_violations(rule, subject_features, &filler_features)
                    {
                        report.push(
                            Diagnostic::new(
                                Severity::Error,
                                "RULE_VALUE_NOT_ALLOWED",
                                format!("{owner:?}: {error}"),
                            )
                            .with_sources(source()),
                        );
                    }
                }
                SignItem::SlotFeatureBinding(binding)
                    if !slot_feature_targets
                        .insert((binding.slot.as_str(), binding.feature.as_str())) =>
                {
                    report.push(
                        Diagnostic::new(
                            Severity::Error,
                            "SLOT_FEATURE_DUPLICATE_TARGET",
                            format!(
                                "{owner:?} assigns slot feature {}.{} more than once",
                                binding.slot, binding.feature
                            ),
                        )
                        .with_sources(vec![DiagnosticSource {
                            owner: owner.to_owned(),
                            path: Some(format!(
                                "syn.slot_features.{}.{}",
                                binding.slot, binding.feature
                            )),
                            location: binding.source,
                        }]),
                    );
                }
                _ => {}
            }
        }
    };
    for trait_def in &language.traits {
        // [A] 3-2:trait 的視圖走**展開**,不走投影的內容那一半。展開會遞迴把
        // 祖先的內容拉進來,而且與真實編譯同一條路——驗證看到的不會與編譯產出分岔。
        // 展開失敗時退回空視圖:那個錯誤由編譯路徑自己報,這裡不重複也不假裝。
        let effective = trait_validation_view(language, externals, registry, &trait_def.name);
        // P71 增修 D:**trait 的 `$self` 靜態未知**,故與 filler 同樣用全域上界。
        // trait 是模板,合成後的 sign 帶什麼 feature 不由它決定:菱形繼承下
        // `Right` 的規則合法地 guard 在**兄弟** `Left` 宣告的 feature 上
        // (`m1pp_system::inherited_rules_are_diamond_deduplicated_…` 即此形狀),
        // 用 trait 自己的繼承視野去嚴查會誤擋。嚴查留給具體 sign——它的
        // feature 集合是封閉的。
        let context = ItemContext {
            slots: &construction::slots_of(&effective),
            subject_features: &filler_features,
        };
        for block in &trait_def.blocks {
            validate_items(&trait_def.name, &block.items, false, &context);
        }
    }
    for sign in &language.signs {
        let effective = registry.effective_sign(sign);
        let context = ItemContext {
            slots: &construction::slots_of(&effective),
            subject_features: &visible_features(&effective),
        };
        validate_items(&sign.name, &sign.items, true, &context);
    }
}

pub(super) fn validate_origin_graph(language: &Language, report: &mut ValidationReport) {
    conlang_observability::trace_entry!("language::system::validation", "validate_origin_graph");
    let names: BTreeSet<_> = language
        .signs
        .iter()
        .map(|sign| sign.name.as_str())
        .collect();
    for sign in &language.signs {
        let Some(origin) = sign.origin() else {
            continue;
        };
        if !origin.0.contains("::") && !names.contains(origin.0.as_str()) {
            report.push(
                Diagnostic::new(
                    Severity::Error,
                    "META_ORIGIN_UNKNOWN",
                    format!(
                        "sign {:?} has unknown local origin {:?}",
                        sign.name, origin.0
                    ),
                )
                .with_sources(vec![DiagnosticSource {
                    owner: sign.name.clone(),
                    path: Some("origin".to_owned()),
                    location: SourceLocation::unknown(),
                }]),
            );
        }
    }

    let mut reported = BTreeSet::new();
    for start in &language.signs {
        let mut path = Vec::<String>::new();
        let mut current = start;
        loop {
            if let Some(at) = path.iter().position(|name| name == &current.name) {
                let mut cycle = path[at..].to_vec();
                cycle.sort();
                if reported.insert(cycle.clone()) {
                    report.push(Diagnostic::new(
                        Severity::Error,
                        "META_ORIGIN_CYCLE",
                        format!("origin cycle among {}", cycle.join(", ")),
                    ));
                }
                break;
            }
            path.push(current.name.clone());
            let Some(origin) = current.origin() else {
                break;
            };
            if origin.0.contains("::") {
                break;
            }
            let Some(next) = language.sign_named(&origin.0) else {
                break;
            };
            current = next;
        }
    }
}

pub(super) fn validate_duplicate_signs(language: &Language, report: &mut ValidationReport) {
    conlang_observability::trace_entry!("language::system::validation", "validate_duplicate_signs");
    let mut seen = BTreeSet::new();
    for sign in &language.signs {
        if !seen.insert(&sign.name) {
            report.push(
                Diagnostic::new(
                    Severity::Error,
                    "SIGN_DUPLICATE",
                    format!("duplicate sign {:?}", sign.name),
                )
                .with_sources(vec![DiagnosticSource {
                    owner: sign.name.clone(),
                    path: None,
                    location: SourceLocation::unknown(),
                }]),
            );
        }
    }
}

/// B1:模板裡兩個引用**緊鄰、中間無任何字元**時,回傳那一對的名字。
///
/// 這是「兩個詞素黏成一個」的徵兆:`expand_phon_template` 是純字串代換,
/// `build_phrase` 只會看到一串音段、沒有詞素縫,`@stage word` 規則因此無從命中。
///
/// **Warning 而非 Error**:融合本身合法——非串接形態就要這樣寫
/// (阿拉伯語詞根 `/{$slot.c1}a{$slot.c2}a{$slot.c3}a/` 是三個槽一個詞素)。
/// 引擎不推斷詞素結構(P96),只在看起來像漏寫時出聲。
fn fused_reference_pair(inner: &str) -> Option<(String, String)> {
    let at = inner.find("}{")?;
    let left = inner[..at].rsplit('{').next()?.trim().to_owned();
    let right = inner[at + 2..].split('}').next()?.trim().to_owned();
    Some((left, right))
}

fn template_references(template: &str) -> Result<Vec<String>, String> {
    let mut references = Vec::new();
    let mut chars = template.char_indices().peekable();
    while let Some((at, ch)) = chars.next() {
        if ch == '}' {
            return Err(format!("unmatched `}}` at byte {at}"));
        }
        if ch != '{' {
            continue;
        }
        let mut name = String::new();
        let mut closed = false;
        for (_, inner) in chars.by_ref() {
            if inner == '}' {
                closed = true;
                break;
            }
            if inner == '{' {
                return Err(format!("nested `{{` at byte {at}"));
            }
            name.push(inner);
        }
        if !closed {
            return Err(format!("unclosed `{{` at byte {at}"));
        }
        let name = name.trim();
        if name.is_empty() {
            return Err(format!("empty slot reference at byte {at}"));
        }
        if name.contains('[') {
            let part =
                crate::phon_parts::PhonPartRef::parse(name).map_err(|error| error.to_string())?;
            if let reference::Subject::Slot(slot) = part.subject {
                references.push(slot);
            }
            continue;
        }
        // 括號的良構性(未閉合/巢狀)與括號**內容**的良構性是兩件事;
        // 前者在上面,後者交給 reference。
        let read = reference::parse(&reference::SUBJECT_ONLY, name)
            .map_err(|error| format!("`{{{name}}}` at byte {at}: {error}"))?;
        // P75 增修 A:構式內部不回指構式本身。phon 模板**就是**這個 sign 的
        // 形式,把 `$self` 求值後嵌進去等於把自己的 surface 嵌進自己的 surface
        // ——無條件遞迴,與 slot 是否存在無關,故不能落到 unknown-slot。
        let Some(slot) = read.slot() else {
            return Err(format!(
                "`{{$self}}` at byte {at} embeds this sign's own surface into itself; \
                 a phon template may only interpolate slots (`{{$slot.NAME}}`)"
            ));
        };
        references.push(slot.to_owned());
    }
    Ok(references)
}

pub(super) fn validate_constructions_and_local_phon(
    language: &Language,
    registry: &OntologyRegistry,
    global_phon_source: Option<&str>,
    report: &mut ValidationReport,
) {
    conlang_observability::trace_entry!(
        "language::system::validation",
        "validate_constructions_and_local_phon"
    );
    for local in &language.signs {
        let effective = registry.effective_sign(local);
        let slots = construction::slots_of(&effective);
        let declared_mapping = construction::slot_map_of(&effective);
        if slots.is_empty() && !declared_mapping.ops().is_empty() {
            report.push(Diagnostic::new(
                Severity::Error,
                "SLOT_MAP_WITHOUT_SLOTS",
                format!(
                    "sign {:?} declares slot mapping but is not a construction",
                    effective.name
                ),
            ));
        }
        if !slots.is_empty() {
            let mut used_slots = BTreeSet::new();
            for item in &effective.items {
                if let SignItem::PhonPart(part) = item {
                    if let Some(template) = &part.template {
                        used_slots.extend(
                            reference::scan_phon_interpolations(template)
                                .iter()
                                .filter_map(|r| r.slot().map(str::to_owned)),
                        );
                    }
                }
            }
            for rule in effective.items.iter().filter_map(|item| match item {
                SignItem::Rule(rule) | SignItem::FeatureRule(rule) if rule.dim != Dim::Phon => {
                    Some(rule)
                }
                _ => None,
            }) {
                used_slots.extend(synchronic::rule_slot_references(rule));
                for error in synchronic::validate_rule(rule, registry, &slots) {
                    report.push(
                        Diagnostic::new(
                            Severity::Error,
                            "RULE_INVALID",
                            format!("{:?}: {error}", effective.name),
                        )
                        .with_sources(vec![DiagnosticSource {
                            owner: effective.name.clone(),
                            path: Some(format!("rule {}", rule.id)),
                            location: rule.source,
                        }]),
                    );
                }
            }
            if let Err(error) =
                construction::validate_slot_mapping(&effective, &SlotMap::identity())
            {
                report.push(Diagnostic::new(
                    Severity::Error,
                    "SLOT_MAP_INVALID",
                    format!("construction {:?}: {error}", effective.name),
                ));
            }
            for operation in declared_mapping.ops() {
                let (slot, filler_name, candidates, residual) = match operation {
                    SlotMapOp::AutoFill { slot, filler } => {
                        let Some(filler_sign) = language.sign_named(filler) else {
                            report.push(Diagnostic::new(
                                Severity::Error,
                                "SLOT_MAP_UNKNOWN_FILLER",
                                format!(
                                    "construction {:?} auto-fills {slot:?} with unknown sign {filler:?}",
                                    effective.name
                                ),
                            ));
                            continue;
                        };
                        (slot, filler.as_str(), vec![filler_sign], Vec::new())
                    }
                    SlotMapOp::AutoFillCall { slot, filler } => {
                        // Dynamic result constraints are checked on the selected value.
                        let Some(name) = filler.callee.named() else {
                            continue;
                        };
                        let (candidates, parameters) = if let Some(sign) = language.sign_named(name)
                        {
                            (
                                vec![sign],
                                construction::parameters_of(&registry.effective_sign(sign)),
                            )
                        } else if let Some(paradigm) = language.paradigm_named(name) {
                            let candidates = paradigm
                                .selector
                                .branches
                                .iter()
                                .filter_map(|branch| match &branch.result {
                                    Expression::SignApplication(application) => application
                                        .callee
                                        .named()
                                        .and_then(|name| language.sign_named(name)),
                                    _ => None,
                                })
                                .collect::<Vec<_>>();
                            (
                                candidates,
                                paradigm_parameters(language, registry, name).unwrap_or_default(),
                            )
                        } else {
                            report.push(Diagnostic::new(
                                    Severity::Error,
                                    "SLOT_MAP_UNKNOWN_CALLABLE",
                                    format!(
                                        "construction {:?} auto-fills {slot:?} with unknown callable {:?}",
                                        effective.name, filler.callee
                                    ),
                                ));
                            continue;
                        };
                        let mut supplied = BTreeSet::new();
                        for argument in &filler.arguments {
                            let name = match &argument.name {
                                Some(name) => Some(name.as_str()),
                                None if parameters.len() == 1 => Some(parameters[0].name.as_str()),
                                None => None,
                            };
                            if let Some(name) = name {
                                supplied.insert(name.to_owned());
                            }
                        }
                        let residual = parameters
                            .into_iter()
                            .filter(|parameter| !supplied.contains(&parameter.name))
                            .collect::<Vec<_>>();
                        (slot, name, candidates, residual)
                    }
                    _ => continue,
                };
                let Some(constraint) = slots
                    .iter()
                    .find(|candidate| candidate.name == *slot)
                    .map(|candidate| &candidate.constraint)
                else {
                    continue;
                };
                if residual.iter().any(|parameter| !parameter.optional) {
                    report.push(Diagnostic::new(
                        Severity::Error,
                        "SLOT_MAP_AUTOFILL_UNSATURATED",
                        format!(
                            "construction {:?} auto-fill callable {filler_name:?} leaves required parameters",
                            effective.name
                        ),
                    ));
                }
                for filler_sign in candidates {
                    let effective_filler = registry.effective_sign(filler_sign);
                    let categories = registry.sign_categories(&effective_filler);
                    if !constraint.is_satisfied_by_instance(
                        &categories,
                        Some(&effective_filler.id),
                        registry,
                    ) {
                        report.push(Diagnostic::new(
                            Severity::Error,
                            "SLOT_MAP_FILLER_CATEGORY",
                            format!(
                                "construction {:?} slot {slot:?} requires [{}], but auto-fill member {:?} has {categories:?}",
                                effective.name,
                                constraint.display_name(),
                                filler_sign.name
                            ),
                        ));
                    }
                }
            }
            let slot_names: Vec<_> = slots.iter().map(|slot| slot.name.as_str()).collect();
            let phon = effective
                .project(Dim::Phon, registry)
                .get("phon")
                .map(str::to_owned);
            match phon {
                None if crate::phon_parts::has_parts(&effective) => {}
                None => report.push(Diagnostic::new(
                    Severity::Error,
                    "CONSTRUCTION_PHON_MISSING",
                    format!("construction {:?} has no phon template", effective.name),
                )),
                Some(value) => {
                    let inner = value
                        .strip_prefix('/')
                        .and_then(|inner| inner.strip_suffix('/'))
                        .unwrap_or(&value);
                    if let Some((left, right)) = fused_reference_pair(inner) {
                        report.push(Diagnostic::new(
                            Severity::Warning,
                            "TEMPLATE_ADJACENT_SLOTS_FUSED",
                            format!(
                                "construction {:?} template puts {left:?} and {right:?} side by \
                                 side with nothing between them — they fuse into one morph. If \
                                 they are two morphemes, write `+` between them (P96)",
                                effective.name
                            ),
                        ));
                    }
                    match template_references(inner) {
                        Err(error) => report.push(Diagnostic::new(
                            Severity::Error,
                            "CONSTRUCTION_TEMPLATE_INVALID",
                            format!("construction {:?}: {error}", effective.name),
                        )),
                        Ok(references) => {
                            for reference in references {
                                used_slots.insert(reference.clone());
                                if !slot_names.contains(&reference.as_str()) {
                                    report.push(Diagnostic::new(
                                    Severity::Error,
                                    "CONSTRUCTION_TEMPLATE_UNKNOWN_SLOT",
                                    format!(
                                        "construction {:?} template refers to unknown slot {reference:?}",
                                        effective.name
                                    ),
                                ));
                                }
                            }
                        }
                    }
                }
            }
            for realization in effective.items.iter().filter_map(|item| match item {
                SignItem::Realization(realization) => Some(realization),
                _ => None,
            }) {
                {
                    let case = &realization.expression;
                    if let Some(slot) = case.scrutinee.as_deref().and_then(scrutinee_slot) {
                        used_slots.insert(slot);
                    }
                    for branch in &case.branches {
                        if let crate::CaseCondition::Guard(guard) = &branch.condition {
                            used_slots.extend(synchronic::realization_guard_slot_references(guard));
                        }
                        // P93:分支模板可能住在 phon fragment 裡。漏掉這一支會讓
                        // 分支專用的槽被誤判成沒人用。
                        if let Some(template) = branch.result.phon_base_template() {
                            if let Some(inner) = template
                                .strip_prefix('/')
                                .and_then(|value| value.strip_suffix('/'))
                            {
                                if let Ok(references) = template_references(inner) {
                                    used_slots.extend(references);
                                }
                            }
                        }
                    }
                }
            }
            for constraint in effective.items.iter().filter_map(|item| match item {
                SignItem::Constraint(constraint) => Some(constraint),
                _ => None,
            }) {
                for operand in [&constraint.left, &constraint.right] {
                    // 解析不出主體就是解析不出——不再退回把整串當 slot 名,
                    // 否則裸寫法會靜默地繼續通過。
                    let slot = reference::parse(&reference::CONSTRAINT_OPERAND, operand)
                        .ok()
                        .and_then(|reference| reference.slot().map(str::to_owned))
                        .or_else(|| {
                            crate::phon_parts::PhonPartRef::parse(operand)
                                .ok()
                                .and_then(|part| match part.subject {
                                    reference::Subject::Slot(name) => Some(name),
                                    _ => None,
                                })
                        });
                    if crate::phon_parts::PhonPartRef::parse(operand)
                        .is_ok_and(|part| part.subject == reference::Subject::SelfSign)
                    {
                        continue;
                    }
                    if slot
                        .as_deref()
                        .is_some_and(|slot| slot_names.contains(&slot))
                    {
                        used_slots.insert(slot.expect("checked above"));
                    } else {
                        report.push(Diagnostic::new(
                            Severity::Error,
                            "CONSTRAINT_UNKNOWN_SLOT",
                            format!(
                                "construction {:?} constraint operand {operand:?} does not name a known slot",
                                effective.name
                            ),
                        ));
                    }
                }
            }
            for (path, value) in effective.project(Dim::Sem, registry).defs {
                let Some(reference) = value
                    .strip_prefix('{')
                    .and_then(|inner| inner.strip_suffix('}'))
                    .and_then(|inner| reference::parse(&reference::SUBJECT_ONLY, inner).ok())
                    .and_then(|read| read.slot().map(str::to_owned))
                else {
                    continue;
                };
                let reference = reference.as_str();
                if reference.is_empty() || !slot_names.contains(&reference) {
                    report.push(
                        Diagnostic::new(
                            Severity::Error,
                            "CONSTRUCTION_SEM_UNKNOWN_SLOT",
                            format!(
                                "construction {:?} semantic field {path:?} refers to unknown slot {reference:?}",
                                effective.name
                            ),
                        )
                        .with_sources(vec![DiagnosticSource {
                            owner: effective.name.clone(),
                            path: Some(path),
                            location: SourceLocation::unknown(),
                        }]),
                    );
                } else {
                    used_slots.insert(reference.to_owned());
                }
            }
            for binding in effective.items.iter().filter_map(|item| match item {
                SignItem::RoleBinding(binding) => Some(binding),
                _ => None,
            }) {
                used_slots.insert(binding.slot.clone());
            }
            for binding in effective.items.iter().filter_map(|item| match item {
                SignItem::SlotFeatureBinding(binding) => Some(binding),
                _ => None,
            }) {
                used_slots.insert(binding.slot.clone());
                if let Ok(read) = reference::parse(&reference::SLOT_SYN_FEATURE, &binding.value) {
                    if let Some(slot) = read.slot() {
                        used_slots.insert(slot.to_owned());
                    }
                }
            }
            let has_meaning = !effective.project(Dim::Sem, registry).defs.is_empty()
                || effective
                    .items
                    .iter()
                    .any(|item| matches!(item, SignItem::RoleDecl(_) | SignItem::RoleBinding(_)))
                || !effective.project(Dim::Prag, registry).defs.is_empty();
            if !has_meaning {
                report.push(Diagnostic::new(
                    Severity::Warning,
                    "CONSTRUCTION_MEANING_MISSING",
                    format!(
                        "construction {:?} has no sem/prag meaning or function pole",
                        effective.name
                    ),
                ));
            }
            for slot in &slots {
                if !used_slots.contains(&slot.name) {
                    report.push(Diagnostic::new(
                        Severity::Warning,
                        "CONSTRUCTION_SLOT_UNUSED",
                        format!(
                            "construction {:?} declares unused slot {:?}",
                            effective.name, slot.name
                        ),
                    ));
                }
            }
        }

        let Some(global_phon_source) = global_phon_source else {
            continue;
        };
        let phon_rules: Vec<_> = effective
            .items
            .iter()
            .filter_map(|item| match item {
                SignItem::Rule(rule) if rule.dim == Dim::Phon => Some(rule),
                _ => None,
            })
            .collect();
        if phon_rules.is_empty() {
            continue;
        }
        let mut source = global_phon_source.to_owned();
        let mut number = 1_000_000u32;
        let mut emit_error = None;
        for rule in &phon_rules {
            if let Err(error) = codegen::emit_rule(&mut source, &mut number, rule) {
                emit_error = Some((rule, error.to_string()));
                break;
            }
        }
        let compile_error = emit_error
            .map(|(rule, message)| (rule.source, message))
            .or_else(|| {
                tshiatun_dsl::compile(&source)
                    .err()
                    .map(|error| (phon_rules[0].source, error.to_string()))
            });
        if let Some((location, message)) = compile_error {
            report.push(
                Diagnostic::new(
                    Severity::Error,
                    "PHON_LOCAL_RULE_INVALID",
                    format!("sign {:?}: {message}", effective.name),
                )
                .with_sources(vec![DiagnosticSource {
                    owner: effective.name.clone(),
                    path: Some("phon rule".to_owned()),
                    location,
                }]),
            );
        }
    }
}

pub(super) fn validate_source_language(
    std: &Language,
    effective_source: &Language,
    available_exports: &BTreeMap<String, LibraryId>,
) -> ValidationReport {
    conlang_observability::trace_entry!("language::system::validation", "validate_source_language");
    let (registry, ontology_diags) = OntologyRegistry::build(&[std, effective_source]);
    let registry = registry.with_available(available_exports.clone());
    let mut report = registry.validation_report(&[std, effective_source], &ontology_diags);
    // [A] 第 1 步:只吃 ① Source——展開會把 `TraitUse` 消去
    report.extend(crate::ontology::belongs_reference_diagnostics(&[
        std,
        effective_source,
    ]));
    validate_duplicate_signs(effective_source, &mut report);

    // [A] 3-3:**內容級的驗證看展開後的形態。**
    //
    // 兩階段之後 trait 的內容從展開來,而這條路是 `.chg` 每一次原語編輯都會走的
    // (`apply_edit` → `check_document`)。餵 ① Source 的話,`X[n]` 帶進來的內容
    // 在驗證眼裡還不存在——規則引用的 slot、schema 的 feature 全都會誤報找不到。
    //
    // 展開失敗時退回 ① Source:那類錯誤(環、未知 trait)由 registry 與編譯路徑
    // 各自報,這裡不重複;而退回讓其餘檢查仍然跑得完,不會因為一個展開錯誤就
    // 讓整份報告變空。
    //
    // 成本實測:展開佔 `check_document` 的 **1–4%**(20/100/400 signs,release)
    // ——`check_document` 本身有約 3.5 ms 的固定開銷(每次重建 std registry),
    // 展開相對它是雜訊。
    let expanded = crate::compile::expand_traits_with(effective_source, &[std])
        .unwrap_or_else(|_| effective_source.clone());

    validate_defs_and_rules(std, &[], &registry, &mut report);
    validate_defs_and_rules(&expanded, &[std], &registry, &mut report);
    validate_typed_schemas(std, &[], &registry, &mut report);
    validate_typed_schemas(&expanded, &[std], &registry, &mut report);
    validate_paradigms(&expanded, &registry, &mut report);
    validate_fp_expressions(&expanded, &registry, &mut report);
    report.extend(crate::ontology::type_param_bound_diagnostics(
        &[std, &expanded],
        &registry,
    ));
    validate_origin_graph(effective_source, &mut report);
    validate_constructions_and_local_phon(&expanded, &registry, None, &mut report);
    report
}

/// Library selection failures have the same diagnostic at both checking entry points.
fn with_resolved_libraries(
    spec: &LibrarySpec,
    check: impl FnOnce(&ResolvedPackages) -> ValidationReport,
) -> ValidationReport {
    match library::embedded_catalog().and_then(|catalog| catalog.resolve_legacy(spec)) {
        Ok(packages) => check(&packages),
        Err(error) => {
            let mut report = ValidationReport::new();
            report.push(Diagnostic::new(
                Severity::Error,
                "LIBRARY_SELECTION_INVALID",
                error.to_string(),
            ));
            report
        }
    }
}

/// Validate caller source with the default enabled standard libraries without
/// lowering or phonological code generation.
pub fn check_language(language: &Language) -> ValidationReport {
    conlang_observability::trace_entry!("language::system::validation", "check_language");
    check_language_with_libraries(language, &LibrarySpec::default())
}

/// Validate caller source with an explicit embedded-library selection.  A
/// catalog/configuration failure is represented as a normal diagnostic so
/// edit callers never need to panic or attempt code generation for checking.
pub fn check_language_with_libraries(language: &Language, spec: &LibrarySpec) -> ValidationReport {
    conlang_observability::trace_entry!(
        "language::system::validation",
        "check_language_with_libraries"
    );
    with_resolved_libraries(spec, |packages| {
        check_language_with_packages(language, packages)
    })
}

/// Validate with one already-resolved package snapshot.  This is the v2
/// canonical entry point; no catalog or filesystem lookup occurs here.
pub fn check_language_with_packages(
    language: &Language,
    packages: &ResolvedPackages,
) -> ValidationReport {
    conlang_observability::trace_entry!(
        "language::system::validation",
        "check_language_with_packages"
    );
    let (std, effective_source) = match packages.compilation_sources(language) {
        Ok(sources) => sources,
        Err(message) => {
            let mut report = ValidationReport::new();
            report.push(
                if message.starts_with("TYPE_")
                    || message.starts_with("NESTED_")
                    || message.starts_with("TEMPLATE_")
                    || message.starts_with("SIGN_DUPLICATE:")
                    || message.starts_with("ONTOLOGY_DUPLICATE_TRAIT:")
                {
                    crate::specialization::diagnostic(message)
                } else {
                    Diagnostic::new(Severity::Error, "PACKAGE_SYMBOL_RESOLUTION", message)
                },
            );
            return report;
        }
    };
    let prepared = match crate::specialization::prepare(&std, &effective_source) {
        Ok(prepared) => prepared,
        Err(message) => {
            let mut report = ValidationReport::new();
            report.push(crate::specialization::diagnostic(message));
            return report;
        }
    };
    let mut report = validate_source_language(
        &prepared.standard,
        &prepared.language,
        packages.available_exports(),
    );
    if let Some((std, source)) = &prepared.abstract_validation {
        let abstract_report = validate_source_language(std, source, packages.available_exports());
        for diagnostic in abstract_report
            .diagnostics()
            .iter()
            .filter(|d| d.severity == Severity::Error)
        {
            if !report.diagnostics().contains(diagnostic) {
                report.push(diagnostic.clone());
            }
        }
    }
    report
}

/// Validate both sidecar/source identity invariants and synchronic language
/// invariants.  The caller document remains immutable.
pub fn check_document(document: &crate::LanguageDocument, spec: &LibrarySpec) -> ValidationReport {
    conlang_observability::trace_entry!("language::system::validation", "check_document");
    with_resolved_libraries(spec, |packages| {
        check_document_with_packages(document, packages)
    })
}

pub fn check_document_with_packages(
    document: &crate::LanguageDocument,
    packages: &ResolvedPackages,
) -> ValidationReport {
    conlang_observability::trace_entry!(
        "language::system::validation",
        "check_document_with_packages"
    );
    let mut report = ValidationReport::new();
    let ids: std::collections::BTreeMap<_, _> = document
        .identities()
        .nodes
        .iter()
        .map(|entry| (entry.id.clone(), entry.kind))
        .collect();
    for binding in &document.identities().refs {
        if !ids.contains_key(&binding.owner) {
            report.push(Diagnostic::new(
                Severity::Error,
                "IDENTITY_REF_OWNER_MISSING",
                format!("reference owner {} is absent", binding.owner),
            ));
        }
        if let crate::RefTargetV1::Local { target } = &binding.target {
            match ids.get(&target.id) {
                None => report.push(Diagnostic::new(
                    Severity::Error,
                    "IDENTITY_REF_DANGLING",
                    format!("reference {} points to absent {}", binding.field, target.id),
                )),
                Some(kind) if *kind != target.expected => report.push(Diagnostic::new(
                    Severity::Error,
                    "IDENTITY_REF_KIND_MISMATCH",
                    format!(
                        "reference {} expects {:?}, found {:?}",
                        binding.field, target.expected, kind
                    ),
                )),
                Some(_) => {}
            }
        }
    }
    report.extend(
        check_language_with_packages(document.language(), packages)
            .diagnostics()
            .iter()
            .cloned(),
    );
    report
}

/// scrutinee 引用的 slot(不論之後讀範疇還是讀欄位)。slot 存在性驗證與
/// used-slot 統計用這個。
fn scrutinee_slot(scrutinee: &str) -> Option<String> {
    let read = reference::parse(&reference::SCRUTINEE, scrutinee).ok()?;
    read.slot().map(str::to_owned)
}
