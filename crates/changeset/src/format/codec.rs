//! Canonical values, fragments, and serialization.
//! Debug: set `CONLANG_LOG=changeset::format::codec=debug` in the host.

use crate::edit::access::phon_container_block;
use crate::edit::model::{Anchor, DetachedNode, NodeUpdate, PrimitiveEdit};
use crate::format::model::{DumpError, ReplayError, ResolvedChangeSet, Selector};
use crate::format::syntax::dump_selector;
use conlang_language::{
    Block, CaseBranch, DerivationKind, Dim, Expression, Language, LanguageDocument, NodeEntryV1,
    NodeKind, NodeRef, PhonBlock, Rule, SenseTransparency, SignDef, SignItem, Stage, TraitDef,
};

pub(crate) fn update_for(
    reference: &NodeRef,
    field: &str,
    value: &str,
) -> Result<NodeUpdate, ReplayError> {
    conlang_observability::trace_entry!("changeset::format::codec", "update_for");
    match (reference.expected, field) {
        (NodeKind::Sign | NodeKind::Trait | NodeKind::Paradigm, "exported") => {
            Ok(NodeUpdate::Exported(parse_bool(value)?))
        }
        (NodeKind::Sign | NodeKind::Trait | NodeKind::Paradigm, "name") => {
            Ok(NodeUpdate::Rename(value.to_owned()))
        }
        (NodeKind::Application, "application") => {
            conlang_language::parser::parse_sign_application_source(value)
                .map(NodeUpdate::SignApplication)
                .map_err(|error| ReplayError::Parse(format!("invalid Sign application: {error}")))
        }
        (NodeKind::CaseBranch, "condition") => {
            conlang_language::parser::parse_case_condition_source(value)
                .map(NodeUpdate::CaseCondition)
                .map_err(|error| ReplayError::Parse(format!("invalid case condition: {error}")))
        }
        (NodeKind::Definition, "path") => Ok(NodeUpdate::DefinitionPath(value.to_owned())),
        (NodeKind::Definition, "value") => Ok(NodeUpdate::DefinitionValue(value.to_owned())),
        (NodeKind::PhonPart, "name") => Ok(NodeUpdate::PhonPartName(value.to_owned())),
        (NodeKind::PhonPart, "template") => Ok(NodeUpdate::PhonPartTemplate(
            (value != "none").then(|| value.to_owned()),
        )),
        (NodeKind::FeatureValue, "value") => Ok(NodeUpdate::FeatureAssignment(value.to_owned())),
        (NodeKind::Rule | NodeKind::FeatureRule, "body") => {
            Ok(NodeUpdate::RuleBody(value.to_owned()))
        }
        (NodeKind::RuleElseBranch | NodeKind::RuleThenBranch, "body") => {
            Ok(NodeUpdate::RuleBranchBody(value.to_owned()))
        }
        (NodeKind::PhonStatement, "body") => Ok(NodeUpdate::RuleBranchBody(value.to_owned())),
        (NodeKind::Slot, "name") => Ok(NodeUpdate::SlotName(value.to_owned())),
        (NodeKind::Case, "selection") => match value {
            "case" | "first_match" => Ok(NodeUpdate::CaseSelection(
                conlang_language::CaseSelection::FirstMatch,
            )),
            "when" | "accumulate" => Ok(NodeUpdate::CaseSelection(
                conlang_language::CaseSelection::Accumulate,
            )),
            _ => Err(ReplayError::Selector(format!(
                "case selection must be `case` or `when`, got {value:?}"
            ))),
        },
        (NodeKind::Case, "match_features") => {
            Ok(NodeUpdate::CaseMatchFeatures(if value.trim().is_empty() {
                Vec::new()
            } else {
                value.split(',').map(str::trim).map(str::to_owned).collect()
            }))
        }
        (NodeKind::Trait, "global") => Ok(NodeUpdate::TraitGlobal(parse_bool(value)?)),
        (NodeKind::Trait, "marker") => Ok(NodeUpdate::TraitMarker(parse_bool(value)?)),
        (NodeKind::Trait, "type_params") => {
            conlang_language::parser::parse_trait_type_param_list(value)
                .map(NodeUpdate::TraitTypeParams)
                .map_err(|error| {
                    ReplayError::Selector(format!("invalid trait type parameters: {error}"))
                })
        }
        (NodeKind::Rule | NodeKind::FeatureRule | NodeKind::PhonBlockNode, "propagate") => {
            Ok(NodeUpdate::Propagate(parse_bool(value)?))
        }
        (NodeKind::Sense, "gloss") => Ok(NodeUpdate::SenseGloss(value.to_owned())),
        (NodeKind::SenseEdge, "kind") => DerivationKind::parse(value)
            .map(NodeUpdate::SenseEdgeKind)
            .ok_or_else(|| {
                ReplayError::Selector(format!(
                    "sense edge kind must be metaphor|metonymy|narrow|broaden, got {value:?}"
                ))
            }),
        (NodeKind::SenseEdge, "transparency") => SenseTransparency::parse(value)
            .map(NodeUpdate::SenseEdgeTransparency)
            .ok_or_else(|| {
                ReplayError::Selector(format!(
                    "sense edge transparency must be transparent|opaque, got {value:?}"
                ))
            }),
        (NodeKind::Slot, "optional") => Ok(NodeUpdate::SlotOptional(parse_bool(value)?)),
        (NodeKind::Belongs, "target") => Ok(NodeUpdate::Belongs(value.to_owned())),
        // `trait_use["Foo"].target = Bar[1]` —— 值的文法**與 `.lang` 表面一致**:
        // `Name[n]` 指定塊,裸 `Name` 是整個 trait(`block: None`)。
        //
        // 用一個欄位承載 name + block 而不是拆兩個,是因為 `.chg` 的
        // `field = value` 只給得起一個字串,而 `update_for` 拿不到文件、
        // 讀不到「另一半現在是什麼」。塞進同一個值就不必為此開放文件存取。
        (NodeKind::TraitUse, "target") => parse_trait_use_target(value),
        (NodeKind::Rule | NodeKind::FeatureRule, "dim") => Ok(NodeUpdate::RuleDimension(
            Dim::parse(value)
                .ok_or_else(|| ReplayError::Selector(format!("unknown dim {value:?}")))?,
        )),
        (NodeKind::Rule | NodeKind::FeatureRule, "stage") => {
            Ok(NodeUpdate::RuleStage(parse_stage(value)?))
        }
        _ => Err(ReplayError::Selector(format!(
            "field {field:?} is not editable on {:?}",
            reference.expected
        ))),
    }
}

/// `Bar[1]` / `Bar` → [`NodeUpdate::TraitUse`]。與 [`dump_trait_use_target`] 互為反函數。
pub(crate) fn parse_trait_use_target(value: &str) -> Result<NodeUpdate, ReplayError> {
    conlang_observability::trace_entry!("changeset::format::codec", "parse_trait_use_target");
    let text = value.trim();
    let Some((name, rest)) = text.split_once('[') else {
        return Ok(NodeUpdate::TraitUse {
            name: text.to_owned(),
            block: None,
        });
    };
    let index = rest.strip_suffix(']').ok_or_else(|| {
        ReplayError::Selector(format!(
            "trait use target must be `Name[n]` or `Name`, got {value:?}"
        ))
    })?;
    let block = index.trim().parse::<u32>().map_err(|_| {
        ReplayError::Selector(format!("trait use block must be a number, got {index:?}"))
    })?;
    Ok(NodeUpdate::TraitUse {
        name: name.trim().to_owned(),
        block: Some(block),
    })
}

/// [`parse_trait_use_target`] 的反向。
pub(crate) fn dump_trait_use_target(name: &str, block: Option<u32>) -> String {
    conlang_observability::trace_entry!("changeset::format::codec", "dump_trait_use_target");
    match block {
        Some(index) => format!("{name}[{index}]"),
        None => name.to_owned(),
    }
}

pub(crate) fn parse_bool(value: &str) -> Result<bool, ReplayError> {
    conlang_observability::trace_entry!("changeset::format::codec", "parse_bool");
    match value.trim() {
        "true" => Ok(true),
        "false" => Ok(false),
        other => Err(ReplayError::Selector(format!(
            "expected `true` or `false`, got {other:?}"
        ))),
    }
}

pub(crate) fn parse_stage(value: &str) -> Result<Stage, ReplayError> {
    conlang_observability::trace_entry!("changeset::format::codec", "parse_stage");
    match value.trim() {
        "stem" => Ok(Stage::Stem),
        "word" => Ok(Stage::Word),
        "phrase" => Ok(Stage::Phrase),
        other => Err(ReplayError::Selector(format!(
            "stage must be stem/word/phrase, got {other:?}"
        ))),
    }
}

pub(crate) fn stage_keyword(stage: Stage) -> &'static str {
    match stage {
        Stage::Stem => "stem",
        Stage::Word => "word",
        Stage::Phrase => "phrase",
    }
}

/// Wrapper name for synthesising a one-item `.lang` fragment so the whole
/// `.lang` parser/printer (and its dimension validation) is reused verbatim.
pub(crate) const FRAGMENT_SIGN: &str = "chg_fragment";

pub(crate) const FRAGMENT_PHON_TRAIT: &str = "ChgPhonFragment";

pub(crate) const FRAGMENT_PHON_RULE: &str = "chg_phon_fragment";

pub(crate) const PHON_ELEMENT_SENTINEL: &str = "__chg_identity__ => __chg_identity__";

/// Parse an `insert into … :` block (a verbatim `.lang` fragment) into one or
/// more detached payloads: a whole `trait`/`sign`, or the sign-body items of a
/// dimension fragment (each item becomes its own `Insert`, so a multi-item
/// block fans out — §④).
pub(crate) fn parse_insert_block(block: &str) -> Result<Vec<DetachedNode>, ReplayError> {
    conlang_observability::trace_entry!("changeset::format::codec", "parse_insert_block");
    let head = block
        .lines()
        .find(|line| !line.trim().is_empty())
        .map(str::trim)
        .unwrap_or("");
    let parse_lang = |source: &str| {
        Language::parse(source)
            .map_err(|error| ReplayError::Parse(format!("insert .lang: {error}")))
    };
    if head.starts_with("Symbol ") || head.starts_with("Class ") {
        let language = parse_lang(block)?;
        let only_symbol_or_class = !language.dsl_decls.is_empty()
            && language.dsl_decls.iter().all(|declaration| {
                declaration.starts_with("Symbol ") || declaration.starts_with("Class ")
            })
            && language.distribution.is_empty()
            && language.traits.is_empty()
            && language.paradigms.is_empty()
            && language.signs.is_empty();
        if !only_symbol_or_class {
            return Err(ReplayError::Parse(
                "a Symbol/Class insert block may contain only Symbol and Class declarations"
                    .to_owned(),
            ));
        }
        return Ok(language
            .dsl_decls
            .into_iter()
            .map(DetachedNode::DslDeclaration)
            .collect());
    }
    let head = head.strip_prefix("export ").unwrap_or(head);
    if head.starts_with("trait ")
        || head.starts_with("global trait ")
        || head.starts_with("marker trait ")
    {
        let language = parse_lang(block)?;
        if language.traits.len() != 1
            || !language.paradigms.is_empty()
            || !language.signs.is_empty()
            || !language.dsl_decls.is_empty()
            || !language.distribution.is_empty()
        {
            return Err(ReplayError::Parse(
                "insert block must contain exactly one trait".to_owned(),
            ));
        }
        return Ok(vec![DetachedNode::Trait(language.traits[0].clone())]);
    }
    if head.starts_with("paradigm ") {
        let language = parse_lang(block)?;
        if language.paradigms.len() != 1
            || !language.traits.is_empty()
            || !language.signs.is_empty()
            || !language.dsl_decls.is_empty()
            || !language.distribution.is_empty()
        {
            return Err(ReplayError::Parse(
                "insert block must contain exactly one paradigm".to_owned(),
            ));
        }
        return Ok(vec![DetachedNode::Paradigm(language.paradigms[0].clone())]);
    }
    if head.starts_with("sign ") {
        let language = parse_lang(block)?;
        if language.signs.len() != 1
            || !language.traits.is_empty()
            || !language.paradigms.is_empty()
            || !language.dsl_decls.is_empty()
            || !language.distribution.is_empty()
        {
            return Err(ReplayError::Parse(
                "insert block must contain exactly one sign".to_owned(),
            ));
        }
        return Ok(vec![DetachedNode::Sign(language.signs[0].clone())]);
    }
    // Rule-chain branches: the body after `else `/`then ` is an opaque rule
    // line (a `DetachedNode::RuleElseBranch`/`RuleThenBranch` string). The
    // parent Rule is addressed with a `…rule[n]` authoring path.
    if let Some(rest) = head.strip_prefix("else ") {
        return Ok(vec![DetachedNode::RuleElseBranch(rest.trim().to_owned())]);
    }
    if let Some(rest) = head.strip_prefix("then ") {
        return Ok(vec![DetachedNode::RuleThenBranch(rest.trim().to_owned())]);
    }
    // P46 S3: `leaf <stmt>` inserts a single statement line into a phon `Leaf`.
    if let Some(rest) = head.strip_prefix("leaf ") {
        return Ok(vec![DetachedNode::PhonStatement(rest.trim().to_owned())]);
    }
    // Otherwise the block is a sign-body item fragment: wrap it in a synthetic
    // sign so the dimension keywords (`syn:`/`phon:`/`slots:`/…) parse in
    // context, then take each produced item.
    let language = parse_lang(&format!("sign {FRAGMENT_SIGN}:\n{block}"))?;
    let items = language
        .signs
        .first()
        .map(|sign| sign.items.as_slice())
        .unwrap_or_default();
    if items.is_empty() {
        return Err(ReplayError::Parse(
            "insert block produced no item".to_owned(),
        ));
    }
    Ok(items.iter().cloned().map(DetachedNode::Item).collect())
}

pub(crate) fn parse_phon_root_block(block: &str) -> Result<PhonBlock, ReplayError> {
    conlang_observability::trace_entry!("changeset::format::codec", "parse_phon_root_block");
    let head = block
        .lines()
        .find(|line| !line.trim().is_empty())
        .map(str::trim)
        .unwrap_or("");
    if head.starts_with("Then")
        || head.starts_with("Else")
        || head.eq_ignore_ascii_case("propagate:")
    {
        return Err(ReplayError::Parse(
            "a phon root block needs a leading statement; leading Then/Else/Propagate has no legal .lang surface"
                .to_owned(),
        ));
    }
    let indented = block
        .lines()
        .map(|line| {
            if line.trim().is_empty() {
                String::new()
            } else {
                format!("        {line}")
            }
        })
        .collect::<Vec<_>>()
        .join("\n");
    let source = format!(
        "global trait {FRAGMENT_PHON_TRAIT}:\n    phon:\n        {FRAGMENT_PHON_RULE}:\n{indented}\n"
    );
    let language = Language::parse(&source)
        .map_err(|error| ReplayError::Parse(format!("phon .lang fragment: {error}")))?;
    language
        .traits
        .first()
        .and_then(|trait_def| trait_def.blocks.first())
        .and_then(|block| block.items.first())
        .and_then(|item| match item {
            SignItem::Rule(rule) => rule.phon_block.clone(),
            _ => None,
        })
        .ok_or_else(|| {
            ReplayError::Parse("phon fragment did not produce a structured block".to_owned())
        })
}

pub(crate) fn parse_phon_insert_block(
    block: &str,
    document: &LanguageDocument,
    parent: &NodeEntryV1,
) -> Result<Vec<DetachedNode>, ReplayError> {
    conlang_observability::trace_entry!("changeset::format::codec", "parse_phon_insert_block");
    if let Some(rest) = block.trim().strip_prefix("leaf ") {
        return Ok(vec![DetachedNode::PhonStatement(rest.trim().to_owned())]);
    }
    let container = phon_container_block(document.language(), &parent.address).map_err(|_| {
        ReplayError::Selector(
            "phon insert needs an existing structured block; use an explicit `.phon_block:` update to bootstrap a flat rule"
                .to_owned(),
        )
    })?;
    let head = block
        .lines()
        .find(|line| !line.trim().is_empty())
        .map(str::trim)
        .unwrap_or("");
    let wrapped;
    let fragment = if head.starts_with("Then") || head.starts_with("Else") {
        wrapped = format!("    {PHON_ELEMENT_SENTINEL}\n{block}");
        wrapped.as_str()
    } else {
        block
    };
    let parsed = parse_phon_root_block(fragment)?;

    let sentinel_element = |elements: &[PhonBlock]| {
        let first_is_sentinel = matches!(
            elements.first(),
            Some(PhonBlock::Leaf(statements))
                if statements.as_slice() == [PHON_ELEMENT_SENTINEL]
        );
        (first_is_sentinel && elements.len() == 2).then(|| elements[1].clone())
    };
    if let PhonBlock::Then(elements) | PhonBlock::Else(elements) = &parsed {
        if let Some(element) = sentinel_element(elements) {
            return Ok(vec![DetachedNode::PhonBlockNode(element)]);
        }
    }

    match split_phon_propagate(container).1 {
        PhonBlock::Leaf(_) => match parsed {
            PhonBlock::Leaf(statements) => Ok(statements
                .into_iter()
                .map(DetachedNode::PhonStatement)
                .collect()),
            _ => Err(ReplayError::Parse(
                "a Leaf phon container accepts statement lines, not a sub-block".to_owned(),
            )),
        },
        PhonBlock::Then(_) | PhonBlock::Else(_) => Ok(vec![DetachedNode::PhonBlockNode(parsed)]),
        PhonBlock::Propagate(_) => unreachable!("split_phon_propagate removes the wrapper"),
    }
}

pub(crate) fn split_phon_propagate(block: &PhonBlock) -> (bool, &PhonBlock) {
    match block {
        PhonBlock::Propagate(inner) => (true, inner),
        other => (false, other),
    }
}

pub(crate) fn render_phon_root_block(block: &PhonBlock) -> Option<String> {
    if matches!(block, PhonBlock::Propagate(_)) {
        return None;
    }
    let mut fragment = Language::new();
    fragment.traits.push(TraitDef {
        exported: false,
        name: FRAGMENT_PHON_TRAIT.to_owned(),
        global: true,
        marker: false,
        type_params: vec![],
        body: (
            vec![Block {
                items: vec![SignItem::Rule(Rule {
                    id: conlang_language::RuleId::local(0),
                    name: Some(FRAGMENT_PHON_RULE.to_owned()),
                    phon_block: Some(block.clone()),
                    propagate: false,
                    body: String::new(),
                    stage: Stage::Word,
                    dim: Dim::Phon,
                    else_chain: Vec::new(),
                    then_chain: Vec::new(),
                    source: conlang_language::SourceLocation::unknown(),
                    branch_sources: Vec::new(),
                })],
            }],
            conlang_language::Language::new(),
        )
            .into(),
    });
    Some(
        fragment
            .dump()
            .lines()
            .skip(3)
            .map(|line| line.strip_prefix("            ").unwrap_or(line))
            .collect::<Vec<_>>()
            .join("\n"),
    )
}

pub(crate) fn render_phon_element_block(block: &PhonBlock) -> Option<String> {
    match block {
        PhonBlock::Propagate(inner) => render_phon_root_block(&PhonBlock::Then(vec![
            PhonBlock::Leaf(vec![PHON_ELEMENT_SENTINEL.to_owned()]),
            PhonBlock::Propagate(inner.clone()),
        ])),
        other => render_phon_root_block(other),
    }
}

/// Render a single sign-body item back to its `.lang` block form (inverse of
/// the item branch of [`parse_insert_block`]): print a synthetic one-item sign,
/// drop the `sign …:` header and dedent one level.
pub(crate) fn render_item_block(item: &SignItem) -> String {
    let mut fragment = Language::new();
    fragment.signs.push(SignDef {
        exported: false,
        id: conlang_language::SignId::synthetic(),
        name: FRAGMENT_SIGN.to_owned(),
        body: (vec![item.clone()]).into(),
    });
    let dumped = fragment.dump();
    dumped
        .lines()
        .skip(1)
        .map(|line| line.strip_prefix("    ").unwrap_or(line))
        .collect::<Vec<_>>()
        .join("\n")
}

/// Parse an `insert into <case> … :` block into `CaseBranch` payloads. The block
/// is re-indented under a synthetic case whose keyword/scrutinee mirror the
/// target case, so the branch grammar parses in the right context. Multi-branch
/// blocks fan out. Scoped to `SignContext` cases (`case:`/`when:` at Sign level).
pub(crate) fn parse_case_branch_block(
    block: &str,
    case: &conlang_language::TypedCase,
) -> Result<Vec<DetachedNode>, ReplayError> {
    conlang_observability::trace_entry!("changeset::format::codec", "parse_case_branch_block");
    if case.expected != conlang_language::ExpressionType::SignContext {
        return Err(ReplayError::Parse(
            "case-branch insert currently supports SignContext `case:`/`when:` cases".to_owned(),
        ));
    }
    let keyword = match case.selection {
        conlang_language::CaseSelection::FirstMatch => "case",
        conlang_language::CaseSelection::Accumulate => "when",
    };
    let header = match &case.scrutinee {
        _ if !case.match_features.is_empty() => {
            format!("    {keyword} [{}]:", case.match_features.join(", "))
        }
        Some(scrutinee) => format!("    {keyword} {scrutinee}:"),
        None => format!("    {keyword}:"),
    };
    let indented = block
        .lines()
        .map(|line| {
            if line.trim().is_empty() {
                String::new()
            } else {
                format!("    {line}")
            }
        })
        .collect::<Vec<_>>()
        .join("\n");
    let wrapped = format!("sign {FRAGMENT_SIGN}:\n{header}\n{indented}");
    let language = Language::parse(&wrapped)
        .map_err(|error| ReplayError::Parse(format!("insert case branch: {error}")))?;
    let branches = language
        .signs
        .first()
        .and_then(|sign| sign.items.first())
        .and_then(|item| match item {
            SignItem::SignExpression(expr) => match &expr.expression {
                Expression::Case(case) => Some(&case.branches),
                _ => None,
            },
            _ => None,
        })
        .filter(|branches| !branches.is_empty())
        .ok_or_else(|| ReplayError::Parse("insert block produced no case branch".to_owned()))?;
    Ok(branches
        .iter()
        .cloned()
        .map(DetachedNode::CaseBranch)
        .collect())
}

/// Render one `CaseBranch` back to its block form (inverse of the branch arm of
/// [`parse_case_branch_block`]): print it inside a synthetic `SignContext` case
/// and strip the `sign …:` + `case:` headers.
pub(crate) fn render_case_branch_block(branch: &CaseBranch) -> String {
    let selection = if matches!(branch.condition, conlang_language::CaseCondition::Else) {
        conlang_language::CaseSelection::Accumulate
    } else {
        conlang_language::CaseSelection::FirstMatch
    };
    let match_features = match &branch.condition {
        conlang_language::CaseCondition::Bundle(values) => (0..values.len())
            .map(|index| format!("syn.__chg_bundle_{index}"))
            .collect(),
        _ => Vec::new(),
    };
    let case = conlang_language::TypedCase {
        selection,
        expected: conlang_language::ExpressionType::SignContext,
        scrutinee: None,
        match_features,
        name: None,
        branches: vec![branch.clone()],
        source: conlang_language::SourceLocation::unknown(),
    };
    let mut fragment = Language::new();
    fragment.signs.push(SignDef {
        exported: false,
        id: conlang_language::SignId::synthetic(),
        name: FRAGMENT_SIGN.to_owned(),
        body: (vec![SignItem::SignExpression(conlang_language::SignExpression {
            expression: Expression::Case(Box::new(case)),
            source: conlang_language::SourceLocation::unknown(),
        })])
        .into(),
    });
    fragment
        .dump()
        .lines()
        .skip(2)
        .map(|line| line.strip_prefix("        ").unwrap_or(line))
        .collect::<Vec<_>>()
        .join("\n")
}

pub(crate) fn dump_node(reference: &NodeRef) -> String {
    conlang_observability::trace_entry!("changeset::format::codec", "dump_node");
    dump_selector(&Selector::Stable(reference.clone()))
}

/// Canonical stable selector for a source node.
///
/// UI and other authoring clients treat this string as an opaque handle and
/// feed it back through the normal `.chg` parser instead of inventing a second
/// selector format.
pub fn stable_node_selector(reference: &NodeRef) -> String {
    dump_node(reference)
}

pub(crate) fn dump_anchor(anchor: &Anchor) -> String {
    conlang_observability::trace_entry!("changeset::format::codec", "dump_anchor");
    match anchor {
        Anchor::Start => "start".to_owned(),
        Anchor::End => "end".to_owned(),
        Anchor::Before(reference) => format!("before {}", dump_node(reference)),
        Anchor::After(reference) => format!("after {}", dump_node(reference)),
    }
}

pub(crate) fn dump_value(value: &str) -> String {
    conlang_observability::trace_entry!("changeset::format::codec", "dump_value");
    if !value.is_empty()
        && value.chars().all(|character| {
            character.is_alphanumeric() || matches!(character, '_' | '-' | ':' | '/' | '.')
        })
    {
        value.to_owned()
    } else {
        format!("\"{}\"", value.replace('"', "\\\""))
    }
}

/// 一種 update 排不排得成 `.chg` 的 `field = value` 一行。
///
/// # 為什麼是**窮盡** match
///
/// 原本以 `_ => None` 收尾,而呼叫端遇到 `None` 時**什麼都不做**——那條編輯就
/// 從排出來的 `.chg` 裡消失了,沒有錯誤、沒有標記。`ResolvedChangeSet::dump()`
/// 是工作副本存檔的路徑(`Session::save_working_copy`),所以那是**存檔會掉編輯**。
///
/// 窮盡 match 讓「新增一個 `NodeUpdate` 變體卻忘了想它怎麼排」變成編譯錯誤
/// ——同 `kind_keyword` 那次的修法(見 `tests/belongs_addressing.rs` 的誌誤)。
/// 回 `None` 仍然合法,但現在是**寫出來的決定**,而且呼叫端會把它變成錯誤而非丟棄。
///
/// 回 `None` 的那些不是懶:它們的酬載是結構(`FeatureValue` 整個節點、
/// `SlotMap` 的操作、typed `case:` 的分支…),一個字串裝不下。要支援得先給
/// 它們各自的表面語法,不是在這裡硬湊。
/// `NodeUpdate` 的變體名,只給 [`DumpError`] 報訊息用。
pub(crate) fn update_kind_name(change: &NodeUpdate) -> &'static str {
    match change {
        NodeUpdate::Exported(_) => "Exported",
        NodeUpdate::Rename(_) => "Rename",
        NodeUpdate::TraitGlobal(_) => "TraitGlobal",
        NodeUpdate::TraitMarker(_) => "TraitMarker",
        NodeUpdate::TraitTypeParams(_) => "TraitTypeParams",
        NodeUpdate::DslDeclaration(_) => "DslDeclaration",
        NodeUpdate::Distribution { .. } => "Distribution",
        NodeUpdate::DefinitionPath(_) => "DefinitionPath",
        NodeUpdate::DefinitionValue(_) => "DefinitionValue",
        NodeUpdate::RuleName(_) => "RuleName",
        NodeUpdate::RuleBody(_) => "RuleBody",
        NodeUpdate::RuleStage(_) => "RuleStage",
        NodeUpdate::RuleDimension(_) => "RuleDimension",
        NodeUpdate::RuleBranchBody(_) => "RuleBranchBody",
        NodeUpdate::Propagate(_) => "Propagate",
        NodeUpdate::SenseGloss(_) => "SenseGloss",
        NodeUpdate::SenseEdgeKind(_) => "SenseEdgeKind",
        NodeUpdate::SenseEdgeTransparency(_) => "SenseEdgeTransparency",
        NodeUpdate::SlotName(_) => "SlotName",
        NodeUpdate::SlotConstraint(_) => "SlotConstraint",
        NodeUpdate::SlotOptional(_) => "SlotOptional",
        NodeUpdate::TraitUse { .. } => "TraitUse",
        NodeUpdate::Belongs(_) => "Belongs",
        NodeUpdate::FeatureDeclaration(_) => "FeatureDeclaration",
        NodeUpdate::FeatureValue(_) => "FeatureValue",
        NodeUpdate::FeatureAssignment(_) => "FeatureAssignment",
        NodeUpdate::SlotFeatureBinding(_) => "SlotFeatureBinding",
        NodeUpdate::SlotMap(_) => "SlotMap",
        NodeUpdate::RoleDeclaration(_) => "RoleDeclaration",
        NodeUpdate::RoleBinding(_) => "RoleBinding",
        NodeUpdate::PhonPartName(_) => "PhonPartName",
        NodeUpdate::PhonPartTemplate(_) => "PhonPartTemplate",
        NodeUpdate::CaseSelection(_) => "CaseSelection",
        NodeUpdate::CaseMatchFeatures(_) => "CaseMatchFeatures",
        NodeUpdate::CaseHeader { .. } => "CaseHeader",
        NodeUpdate::CaseBranch(_) => "CaseBranch",
        NodeUpdate::CaseCondition(_) => "CaseCondition",
        NodeUpdate::SignApplication(_) => "SignApplication",
        NodeUpdate::ExpressionItem(_) => "ExpressionItem",
        NodeUpdate::PhonBlockRoot(_) => "PhonBlockRoot",
        NodeUpdate::Constraint(_) => "Constraint",
    }
}

pub(crate) fn dump_update(change: &NodeUpdate) -> Option<(&'static str, String)> {
    conlang_observability::trace_entry!("changeset::format::codec", "dump_update");
    match change {
        NodeUpdate::Exported(value) => Some(("exported", value.to_string())),
        NodeUpdate::Rename(value) => Some(("name", value.clone())),
        NodeUpdate::DefinitionPath(value) => Some(("path", value.clone())),
        NodeUpdate::DefinitionValue(value) => Some(("value", value.clone())),
        NodeUpdate::PhonPartName(value) => Some(("name", value.clone())),
        NodeUpdate::PhonPartTemplate(value) => {
            Some(("template", value.clone().unwrap_or_else(|| "none".into())))
        }
        NodeUpdate::RuleBody(value) | NodeUpdate::RuleBranchBody(value) => {
            Some(("body", value.clone()))
        }
        NodeUpdate::SlotName(value) => Some(("name", value.clone())),
        NodeUpdate::CaseSelection(value) => Some((
            "selection",
            match value {
                conlang_language::CaseSelection::FirstMatch => "case",
                conlang_language::CaseSelection::Accumulate => "when",
            }
            .to_owned(),
        )),
        NodeUpdate::CaseMatchFeatures(value) => Some(("match_features", value.join(", "))),
        NodeUpdate::CaseCondition(value) => Some((
            "condition",
            conlang_language::printer::format_case_condition(value),
        )),
        NodeUpdate::SignApplication(value) => Some((
            "application",
            conlang_language::printer::format_sign_application(value),
        )),
        NodeUpdate::TraitGlobal(value) => Some(("global", value.to_string())),
        NodeUpdate::TraitMarker(value) => Some(("marker", value.to_string())),
        NodeUpdate::TraitTypeParams(value) => Some((
            "type_params",
            conlang_language::printer::format_trait_type_param_list(value),
        )),
        NodeUpdate::Propagate(value) => Some(("propagate", value.to_string())),
        NodeUpdate::FeatureAssignment(value) => Some(("value", value.clone())),
        NodeUpdate::SenseGloss(value) => Some(("gloss", value.clone())),
        NodeUpdate::SenseEdgeKind(value) => Some(("kind", value.keyword().to_owned())),
        NodeUpdate::SenseEdgeTransparency(value) => {
            Some(("transparency", value.keyword().to_owned()))
        }
        NodeUpdate::SlotOptional(value) => Some(("optional", value.to_string())),
        NodeUpdate::Belongs(value) => Some(("target", value.clone())),
        NodeUpdate::TraitUse { name, block } => {
            Some(("target", dump_trait_use_target(name, *block)))
        }
        NodeUpdate::RuleDimension(dim) => Some(("dim", dim.keyword().to_owned())),
        NodeUpdate::RuleStage(stage) => Some(("stage", stage_keyword(*stage).to_owned())),
        // `phon_block:` 有自己的多行排法,由呼叫端處理,不走 `field = value`。
        NodeUpdate::PhonBlockRoot(_) => None,
        // 以下酬載是結構,一個字串裝不下——要支援得先給它們各自的表面語法。
        // **列在這裡是決定,不是遺漏**;窮盡 match 保證新變體不會靜靜落進來。
        NodeUpdate::DslDeclaration(_)
        | NodeUpdate::Distribution { .. }
        | NodeUpdate::RuleName(_)
        | NodeUpdate::SlotConstraint(_)
        | NodeUpdate::FeatureDeclaration(_)
        | NodeUpdate::FeatureValue(_)
        | NodeUpdate::SlotFeatureBinding(_)
        | NodeUpdate::SlotMap(_)
        | NodeUpdate::RoleDeclaration(_)
        | NodeUpdate::RoleBinding(_)
        | NodeUpdate::CaseHeader { .. }
        | NodeUpdate::CaseBranch(_)
        | NodeUpdate::ExpressionItem(_)
        | NodeUpdate::Constraint(_) => None,
    }
}

impl ResolvedChangeSet {
    pub fn dump(&self) -> Result<String, DumpError> {
        conlang_observability::trace_entry!("changeset::format::codec", "dump");
        let mut output = format!(
            "changeset {}:\n    schema = {}\n    base_source = sha256:{}\n    base_identities = sha256:{}\n",
            self.namespace, self.schema, self.base_source, self.base_identities
        );
        for lock in &self.libraries {
            output.push_str(&format!(
                "    library {}@{} sha256:{}\n",
                lock.package, lock.version, lock.digest
            ));
        }
        if let Some(digest) = &self.package_aliases {
            output.push_str(&format!("    package_aliases = sha256:{digest}\n"));
        }
        for donor in &self.donors {
            output.push_str(&format!("    donor {} {}\n", donor.alias, donor.node));
        }
        for statement in &self.statements {
            output.push_str(&format!("\n    #{}:\n", statement.ordinal));
            for edit in &statement.edits {
                match edit {
                    PrimitiveEdit::Update { node, change } => {
                        if let NodeUpdate::PhonBlockRoot(block) = change {
                            let fragment = render_phon_root_block(block).ok_or(DumpError {
                                kind: "PhonBlockRoot",
                            })?;
                            output.push_str(&format!(
                                "        update {}.phon_block:\n",
                                dump_node(node)
                            ));
                            for line in fragment.lines() {
                                output.push_str("            ");
                                output.push_str(line);
                                output.push('\n');
                            }
                        } else {
                            // **排不出來就報錯,不得跳過。** 跳過會讓存出來的 `.chg`
                            // 少一條編輯,而那份檔案看起來完全正常。
                            let (field, value) = dump_update(change).ok_or(DumpError {
                                kind: update_kind_name(change),
                            })?;
                            output.push_str(&format!(
                                "        update {}.{} = {}\n",
                                dump_node(node),
                                field,
                                dump_value(&value)
                            ));
                        }
                    }
                    PrimitiveEdit::Delete { node } => {
                        output.push_str(&format!("        delete {}\n", dump_node(node)));
                    }
                    PrimitiveEdit::Move {
                        node,
                        new_parent,
                        anchor,
                    } => output.push_str(&format!(
                        "        move {} to {} at {}\n",
                        dump_node(node),
                        dump_node(new_parent),
                        dump_anchor(anchor)
                    )),
                    PrimitiveEdit::Insert {
                        parent,
                        anchor,
                        subtree: DetachedNode::DslDeclaration(declaration),
                    } => {
                        output.push_str(&format!(
                            "        insert into {} at {}:\n            {}\n",
                            dump_node(parent),
                            dump_anchor(anchor),
                            declaration
                        ));
                    }
                    PrimitiveEdit::Insert {
                        parent,
                        anchor,
                        subtree: DetachedNode::Sign(sign),
                    } => {
                        output.push_str(&format!(
                            "        insert sign under {} at {}:\n",
                            dump_node(parent),
                            dump_anchor(anchor)
                        ));
                        let mut fragment = Language::new();
                        fragment.signs.push(sign.clone());
                        for line in fragment.dump().lines() {
                            output.push_str("            ");
                            output.push_str(line);
                            output.push('\n');
                        }
                    }
                    PrimitiveEdit::Insert {
                        parent,
                        anchor,
                        subtree: DetachedNode::Trait(trait_def),
                    } => {
                        output.push_str(&format!(
                            "        insert into {} at {}:\n",
                            dump_node(parent),
                            dump_anchor(anchor)
                        ));
                        let mut fragment = Language::new();
                        fragment.traits.push(trait_def.clone());
                        for line in fragment.dump().lines() {
                            output.push_str("            ");
                            output.push_str(line);
                            output.push('\n');
                        }
                    }
                    PrimitiveEdit::Insert {
                        parent,
                        anchor,
                        subtree: DetachedNode::Paradigm(paradigm),
                    } => {
                        output.push_str(&format!(
                            "        insert into {} at {}:\n",
                            dump_node(parent),
                            dump_anchor(anchor)
                        ));
                        let mut fragment = Language::new();
                        fragment.paradigms.push(paradigm.clone());
                        for line in fragment.dump().lines() {
                            output.push_str("            ");
                            output.push_str(line);
                            output.push('\n');
                        }
                    }
                    PrimitiveEdit::Insert {
                        parent,
                        anchor,
                        subtree: DetachedNode::Item(item),
                    } => {
                        output.push_str(&format!(
                            "        insert into {} at {}:\n",
                            dump_node(parent),
                            dump_anchor(anchor)
                        ));
                        for line in render_item_block(item).lines() {
                            output.push_str("            ");
                            output.push_str(line);
                            output.push('\n');
                        }
                    }
                    PrimitiveEdit::Insert {
                        parent,
                        anchor,
                        subtree: DetachedNode::CaseBranch(branch),
                    } => {
                        output.push_str(&format!(
                            "        insert into {} at {}:\n",
                            dump_node(parent),
                            dump_anchor(anchor)
                        ));
                        for line in render_case_branch_block(branch).lines() {
                            output.push_str("            ");
                            output.push_str(line);
                            output.push('\n');
                        }
                    }
                    PrimitiveEdit::Insert {
                        parent,
                        anchor,
                        subtree:
                            subtree @ (DetachedNode::RuleElseBranch(_)
                            | DetachedNode::RuleThenBranch(_)
                            | DetachedNode::PhonStatement(_)),
                    } => {
                        let (keyword, body) = match subtree {
                            DetachedNode::RuleElseBranch(body) => ("else", body),
                            DetachedNode::RuleThenBranch(body) => ("then", body),
                            DetachedNode::PhonStatement(body) => ("leaf", body),
                            _ => unreachable!(),
                        };
                        output.push_str(&format!(
                            "        insert into {} at {}:\n            {} {}\n",
                            dump_node(parent),
                            dump_anchor(anchor),
                            keyword,
                            body
                        ));
                    }
                    PrimitiveEdit::Insert {
                        parent,
                        anchor,
                        subtree: DetachedNode::PhonBlockNode(block),
                    } => {
                        if let Some(fragment) = render_phon_element_block(block) {
                            output.push_str(&format!(
                                "        insert into {} at {}:\n",
                                dump_node(parent),
                                dump_anchor(anchor)
                            ));
                            for line in fragment.lines() {
                                output.push_str("            ");
                                output.push_str(line);
                                output.push('\n');
                            }
                        }
                    }
                    PrimitiveEdit::Insert { .. } => {}
                }
            }
        }
        Ok(output)
    }
}
