//! Source selector resolution, independent of function evaluation.
//! Debug: `CONLANG_LOG=changeset::format::address=debug`.

use crate::edit::access::{case_at, item_at_address};
use crate::edit::model::Anchor;
use crate::format::model::{ReplayError, Selector, UnresolvedAnchor};
use crate::format::syntax::parse_selector;
use conlang_language::{
    AddressSegment, Language, LanguageDocument, NodeAddress, NodeKind, NodeRef, SignItem,
};
pub(crate) fn resolve_selector(
    selector: &Selector,
    document: &LanguageDocument,
) -> Result<NodeRef, ReplayError> {
    conlang_observability::trace_entry!("changeset::format::address", "resolve_selector");
    let reference = match selector {
        Selector::Stable(reference) => reference.clone(),
        Selector::Language => document.root_ref(),
        Selector::Sign(name) => document
            .ref_for_sign(name)
            .ok_or_else(|| ReplayError::Selector(format!("unknown sign {name:?}")))?,
        Selector::Trait(name) => document
            .ref_for_trait(name)
            .ok_or_else(|| ReplayError::Selector(format!("unknown trait {name:?}")))?,
        Selector::Paradigm(name) => document
            .ref_for_paradigm(name)
            .ok_or_else(|| ReplayError::Selector(format!("unknown paradigm {name:?}")))?,
        Selector::Path(value) => return resolve_authoring_path(value, document),
    };
    document
        .resolve_node(&reference)
        .map_err(|error| ReplayError::Selector(error.to_string()))?;
    Ok(reference)
}

pub(crate) fn resolve_authoring_path(
    value: &str,
    document: &LanguageDocument,
) -> Result<NodeRef, ReplayError> {
    conlang_observability::trace_entry!("changeset::format::address", "resolve_authoring_path");
    let split = if let Some(suffix) = value.strip_prefix("language.") {
        ("language", suffix)
    } else {
        let marker = ").";
        let index = value
            .find(marker)
            .ok_or_else(|| ReplayError::Selector(format!("invalid authoring path {value:?}")))?;
        (&value[..index + 1], &value[index + marker.len()..])
    };
    let mut current = resolve_selector(&parse_selector(split.0)?, document)?;
    for segment in split_path_segments(split.1)? {
        current = resolve_path_child(document, &current, &segment)?;
    }
    Ok(current)
}

pub(crate) fn split_path_segments(value: &str) -> Result<Vec<String>, ReplayError> {
    conlang_observability::trace_entry!("changeset::format::address", "split_path_segments");
    let mut segments = Vec::new();
    let mut start = 0usize;
    let mut depth = 0usize;
    for (index, character) in value.char_indices() {
        match character {
            '[' => depth += 1,
            ']' => depth = depth.saturating_sub(1),
            '.' if depth == 0 => {
                segments.push(value[start..index].to_owned());
                start = index + 1;
            }
            _ => {}
        }
    }
    segments.push(value[start..].to_owned());
    if depth != 0 || segments.iter().any(|segment| segment.is_empty()) {
        return Err(ReplayError::Selector(format!(
            "malformed authoring path {value:?}"
        )));
    }
    Ok(segments)
}

pub(crate) fn selector_argument(segment: &str) -> Result<(&str, &str), ReplayError> {
    conlang_observability::trace_entry!("changeset::format::address", "selector_argument");
    segment
        .split_once('[')
        .and_then(|(kind, rest)| rest.strip_suffix(']').map(|argument| (kind, argument)))
        .ok_or_else(|| ReplayError::Selector(format!("malformed path segment {segment:?}")))
}

/// `[n]` = ordinal（回傳 None）；`["name"]` 或非數字 `[name]` = keyed（回傳 Some(name)）。
pub(crate) fn keyed_name(argument: &str) -> Option<&str> {
    match argument
        .strip_prefix('"')
        .and_then(|rest| rest.strip_suffix('"'))
    {
        Some(name) => Some(name),
        None if argument.parse::<usize>().is_err() => Some(argument),
        None => None,
    }
}

/// 取 case-branch 位址對應的 `@name` 標籤。
pub(crate) fn branch_name_at<'a>(language: &'a Language, address: &NodeAddress) -> Option<&'a str> {
    let (last, rest) = address.0.split_last()?;
    let AddressSegment::CaseBranches(index) = last else {
        return None;
    };
    case_at(language, &NodeAddress(rest.to_vec()))?
        .branches
        .get(*index)?
        .name
        .as_deref()
}

pub(crate) fn resolve_path_child(
    document: &LanguageDocument,
    parent: &NodeRef,
    segment: &str,
) -> Result<NodeRef, ReplayError> {
    conlang_observability::trace_entry!("changeset::format::address", "resolve_path_child");
    let (kind, argument) = selector_argument(segment)?;
    let mut children = document
        .identities()
        .nodes
        .iter()
        .filter(|entry| entry.parent.as_ref() == Some(&parent.id))
        .collect::<Vec<_>>();
    children.sort_by(|left, right| left.address.cmp(&right.address));
    let numeric = || {
        argument.parse::<usize>().map_err(|_| {
            ReplayError::Selector(format!("selector index must be numeric: {segment:?}"))
        })
    };
    let entry = match kind {
        "block" => children
            .iter()
            .filter(|entry| entry.kind == NodeKind::Block)
            .nth(numeric()?)
            .copied(),
        "rule" => {
            // `rule[n]` = ordinal; `rule["name"]`/`rule[name]` = keyed `@name` label.
            let mut rules = children
                .iter()
                .filter(|entry| matches!(entry.kind, NodeKind::Rule | NodeKind::FeatureRule));
            match keyed_name(argument) {
                Some(name) => rules
                    .find(|entry| {
                        matches!(
                            item_at_address(document.language(), &entry.address),
                            Some(SignItem::Rule(rule) | SignItem::FeatureRule(rule))
                                if rule.name.as_deref() == Some(name)
                        )
                    })
                    .copied(),
                None => rules.nth(numeric()?).copied(),
            }
        }
        "case" => {
            let mut cases = children.iter().filter(|entry| entry.kind == NodeKind::Case);
            match keyed_name(argument) {
                Some(name) => cases
                    .find(|entry| {
                        case_at(document.language(), &entry.address)
                            .and_then(|case| case.name.as_deref())
                            == Some(name)
                    })
                    .copied(),
                None => cases.nth(numeric()?).copied(),
            }
        }
        "branch" => {
            let mut branches = children
                .iter()
                .filter(|entry| entry.kind == NodeKind::CaseBranch);
            match keyed_name(argument) {
                Some(name) => branches
                    .find(|entry| branch_name_at(document.language(), &entry.address) == Some(name))
                    .copied(),
                None => branches.nth(numeric()?).copied(),
            }
        }
        // P46 S3: a phon `Leaf` statement.
        "leaf" => children
            .iter()
            .filter(|entry| matches!(entry.address.0.last(), Some(AddressSegment::PhonLeaf(_))))
            .nth(numeric()?)
            .copied(),
        // `then`/`else` descend into a phon block when the parent has one (a phon
        // rule's flat then_chain/else_chain is empty); otherwise they address the
        // flat RuleThenBranch/RuleElseBranch chain.
        "then" => {
            let index = numeric()?;
            children
                .iter()
                .filter(|entry| matches!(entry.address.0.last(), Some(AddressSegment::PhonThen(_))))
                .nth(index)
                .or_else(|| {
                    children
                        .iter()
                        .filter(|entry| entry.kind == NodeKind::RuleThenBranch)
                        .nth(index)
                })
                .copied()
        }
        "else" => {
            let index = numeric()?;
            children
                .iter()
                .filter(|entry| matches!(entry.address.0.last(), Some(AddressSegment::PhonElse(_))))
                .nth(index)
                .or_else(|| {
                    children
                        .iter()
                        .filter(|entry| entry.kind == NodeKind::RuleElseBranch)
                        .nth(index)
                })
                .copied()
        }
        "def" => children.iter().copied().find(|entry| {
            entry.kind == NodeKind::Definition
                && matches!(
                    item_at_address(document.language(), &entry.address),
                    Some(SignItem::Def(def)) if def.path == argument
                )
        }),
        // `feature["syn.category"]`(P71-B):`feature:` 下的賦值是
        // `SignItem::FeatureValue` 而非 `Def`,沒有這個入口就只能靠
        // `node(feature_value, @id)` 寫死穩定 id——見下方 `belongs` 註解所述之弊。
        //
        // 鍵**維度限定**(B2):同名特徵可分屬不同維度,裸 name 有歧義;且與
        // `feature[syn.category]` 同形,使自造欄位遷入 `feature:` 時 `.chg` 側
        // 僅是 `def` → `feature` 的字面替換。
        "feature" => children.iter().copied().find(|entry| {
            entry.kind == NodeKind::FeatureValue
                && matches!(
                    item_at_address(document.language(), &entry.address),
                    Some(SignItem::FeatureValue(value))
                        if format!("{}.{}", value.dim.keyword(), value.name) == argument
                )
        }),
        // `belongs["Verby"]` / `trait_use["Verby"]` —— 依**被引用的名字**定位。
        //
        // 這兩種節點沒有自己的名字,身分就是「指向誰」,故鍵用目標名。沒有它們,
        // 「把 sign 的歸屬改掉」在 `.chg` 裡只能靠 `node(belongs, @id)` 寫死穩定 id
        // ——那是機器排出來的形式,人手寫不出,rebase 後也讀不出意圖。
        "belongs" => {
            let name = keyed_name(argument).unwrap_or(argument);
            children.iter().copied().find(|entry| {
                entry.kind == NodeKind::Belongs
                    && matches!(
                        item_at_address(document.language(), &entry.address),
                        Some(SignItem::TraitMount { name: target, kind: conlang_language::TraitMountKind::Declaration, .. }) if target == name
                    )
            })
        }
        "trait_use" => {
            let name = keyed_name(argument).unwrap_or(argument);
            children.iter().copied().find(|entry| {
                entry.kind == NodeKind::TraitUse
                    && matches!(
                        item_at_address(document.language(), &entry.address),
                        Some(SignItem::TraitMount { name: target, kind, .. })
                            if target == name && !kind.is_declaration()
                    )
            })
        }
        "slot" => children.iter().copied().find(|entry| {
            entry.kind == NodeKind::Slot
                && matches!(
                    item_at_address(document.language(), &entry.address),
                    Some(SignItem::Slot(slot)) if slot.name == argument
                )
        }),
        "phon_part" => children.iter().copied().find(|entry| {
            entry.kind == NodeKind::PhonPart
                && matches!(
                    item_at_address(document.language(), &entry.address),
                    Some(SignItem::PhonPart(part)) if part.name == keyed_name(argument).unwrap_or(argument)
                )
        }),
        "role" => children.iter().copied().find(|entry| {
            entry.kind == NodeKind::RoleDeclaration
                && matches!(
                    item_at_address(document.language(), &entry.address),
                    Some(SignItem::RoleDecl(role)) if role.name == argument
                )
        }),
        // §10.3:`sense["log"]` 依義項名;`edge[n]` 依序數(邊無名字)。
        "sense" => {
            let name = keyed_name(argument).unwrap_or(argument);
            children.iter().copied().find(|entry| {
                entry.kind == NodeKind::Sense
                    && matches!(
                        item_at_address(document.language(), &entry.address),
                        Some(SignItem::Sense(sense)) if sense.name == name
                    )
            })
        }
        "edge" => children
            .iter()
            .filter(|entry| entry.kind == NodeKind::SenseEdge)
            .nth(numeric()?)
            .copied(),
        other => {
            return Err(ReplayError::Selector(format!(
                "unknown path selector {other:?}"
            )))
        }
    };
    entry
        .map(|entry| NodeRef::new(entry.id.clone(), entry.kind))
        .ok_or_else(|| {
            ReplayError::Selector(format!("cannot resolve {segment:?} below {}", parent.id))
        })
}

pub(crate) fn resolve_anchor(
    anchor: &UnresolvedAnchor,
    document: &LanguageDocument,
) -> Result<Anchor, ReplayError> {
    conlang_observability::trace_entry!("changeset::format::address", "resolve_anchor");
    Ok(match anchor {
        UnresolvedAnchor::Start => Anchor::Start,
        UnresolvedAnchor::End => Anchor::End,
        UnresolvedAnchor::Before(selector) => Anchor::Before(resolve_selector(selector, document)?),
        UnresolvedAnchor::After(selector) => Anchor::After(resolve_selector(selector, document)?),
    })
}
