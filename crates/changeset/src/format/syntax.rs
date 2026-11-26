//! ChangeSet syntax parsing.
//! Debug: set `CONLANG_LOG=changeset::format::syntax=debug` in the host.

use crate::format::locks::package_lock_order_key;
use crate::format::model::{
    DonorRef, LibraryLock, ReplayError, Selector, UnresolvedAnchor, UnresolvedChangeSet,
    UnresolvedOperation, UnresolvedStatement, CHANGESET_SCHEMA_V1,
};
use conlang_language::{NodeId, NodeKind, NodeRef};

/// 切一個具名參數 `key: value`。`key` 必須是識別字,否則視為位置參數
/// (例如 selector `sign("x")` 內部雖然沒有冒號,仍走這條保護)。
pub(crate) fn split_named_argument(argument: &str) -> Option<(String, String)> {
    let (key, value) = argument.split_once(':')?;
    let key = key.trim();
    if key.is_empty()
        || !key
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-')
    {
        return None;
    }
    Some((key.to_owned(), unquote_change_value(value.trim())))
}

/// 解析 `name(arg, key: value, …)`。回傳 `None` 表示這行不是呼叫語法
/// (交回給既有的原語語句處理)。
pub(crate) fn parse_call_head(head: &str) -> Option<(String, Vec<String>)> {
    conlang_observability::trace_entry!("changeset::format::syntax", "parse_call_head");
    let head = head.strip_suffix(':').unwrap_or(head).trim_end();
    let open = head.find('(')?;
    let name = head[..open].trim();
    if name.is_empty()
        || !name
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-')
    {
        return None;
    }
    let args = head[open + 1..].strip_suffix(')')?;
    let args = args.trim();
    if args.is_empty() {
        return Some((name.to_owned(), Vec::new()));
    }
    // 以頂層逗號切分(括號內的逗號屬於 selector,如 `sign("a")` 沒有,但保守處理)。
    let mut parts = Vec::new();
    let mut depth = 0usize;
    let mut current = String::new();
    for ch in args.chars() {
        match ch {
            '(' | '[' => {
                depth += 1;
                current.push(ch);
            }
            ')' | ']' => {
                depth = depth.saturating_sub(1);
                current.push(ch);
            }
            ',' if depth == 0 => {
                parts.push(std::mem::take(&mut current));
            }
            _ => current.push(ch),
        }
    }
    parts.push(current);
    Some((
        name.to_owned(),
        parts
            .into_iter()
            .map(|part| part.trim().to_owned())
            .collect(),
    ))
}

pub(crate) fn strip_digest(value: &str) -> String {
    value
        .trim()
        .strip_prefix("sha256:")
        .unwrap_or(value.trim())
        .to_owned()
}

pub(crate) fn split_last_colon(value: &str) -> Result<(&str, u64), ReplayError> {
    conlang_observability::trace_entry!("changeset::format::syntax", "split_last_colon");
    let (namespace, ordinal) = value
        .rsplit_once(':')
        .ok_or_else(|| ReplayError::Parse(format!("invalid NodeId {value:?}")))?;
    let ordinal = ordinal
        .parse()
        .map_err(|_| ReplayError::Parse(format!("invalid NodeId ordinal {value:?}")))?;
    Ok((namespace, ordinal))
}

/// `.chg` 的 `node(<kind>, @id)` 關鍵字 → `NodeKind`。
///
/// 必須是 [`kind_keyword`] 的**反函數**(除了 `FeatureRule` 與 `Rule` 刻意共用
/// `"rule"`——全庫都把兩者當同一種處理)。兩表對不上就會排出自己讀不回來的 `.chg`,
/// 見 `kind_keyword` 的誌誤。
pub(crate) fn parse_kind(value: &str) -> Result<NodeKind, ReplayError> {
    conlang_observability::trace_entry!("changeset::format::syntax", "parse_kind");
    match value.trim() {
        "language" => Ok(NodeKind::Language),
        "dsl_declaration" => Ok(NodeKind::DslDeclaration),
        "distribution" => Ok(NodeKind::Distribution),
        "trait" => Ok(NodeKind::Trait),
        "paradigm" => Ok(NodeKind::Paradigm),
        "sign" => Ok(NodeKind::Sign),
        "block" => Ok(NodeKind::Block),
        "trait_use" => Ok(NodeKind::TraitUse),
        "belongs" => Ok(NodeKind::Belongs),
        "pass" => Ok(NodeKind::Pass),
        "definition" | "def" => Ok(NodeKind::Definition),
        "slot" => Ok(NodeKind::Slot),
        "slot_map" => Ok(NodeKind::SlotMap),
        "feature_declaration" => Ok(NodeKind::FeatureDeclaration),
        "feature_value" => Ok(NodeKind::FeatureValue),
        "slot_feature_binding" => Ok(NodeKind::SlotFeatureBinding),
        "role" => Ok(NodeKind::RoleDeclaration),
        "role_binding" => Ok(NodeKind::RoleBinding),
        "phon_part" => Ok(NodeKind::PhonPart),
        "rule" => Ok(NodeKind::Rule),
        "then" => Ok(NodeKind::RuleThenBranch),
        "else" => Ok(NodeKind::RuleElseBranch),
        "phon_statement" => Ok(NodeKind::PhonStatement),
        "sense" => Ok(NodeKind::Sense),
        "sense_edge" => Ok(NodeKind::SenseEdge),
        "phon_block" => Ok(NodeKind::PhonBlockNode),
        "application" => Ok(NodeKind::Application),
        "case" => Ok(NodeKind::Case),
        "case_branch" => Ok(NodeKind::CaseBranch),
        "constraint" => Ok(NodeKind::Constraint),
        other => Err(ReplayError::Parse(format!("unknown node kind {other:?}"))),
    }
}

/// `NodeKind` → `.chg` 的 `node(<kind>, @id)` 關鍵字。
///
/// ## 誌誤:為什麼不能有 `_ =>` 兜底
///
/// 這裡原本以 `_ => "node"` 收尾,而 [`parse_kind`] 不認得 `"node"`。後果不是「少一種
/// 寫法」,是**排出一份自己讀不回來的 `.chg`**:手改 `.lang` 把 `belongs Verby` 改成
/// `belongs Nouny`,`reconstruct` 正確產出 `Update{ Belongs }`,`dump()` 排成
/// `update node(node, @evo:root:6).target = Nouny`,再讀就是
/// `CHANGESET_PARSE: unknown node kind "node"`。
///
/// 落進兜底的有 10 種 kind,其中 7 種有可編輯欄位(`TraitUse`/`Belongs`/`SlotMap`/
/// `FeatureDeclaration`/`FeatureValue`/`SlotFeatureBinding`/`RoleBinding`),
/// 也就是七種改動都排不出可用的 changeset。
///
/// 故此處**刻意窮盡**:新增 `NodeKind` 時編譯器會擋下來,逼人同時在 `parse_kind`
/// 補上對應的一行。兩表的一致性由 `kind_keyword_round_trips_for_every_node_kind` 釘住。
pub(crate) fn kind_keyword(kind: NodeKind) -> &'static str {
    match kind {
        NodeKind::Pass => "pass",
        NodeKind::Language => "language",
        NodeKind::DslDeclaration => "dsl_declaration",
        NodeKind::Distribution => "distribution",
        NodeKind::Trait => "trait",
        NodeKind::Paradigm => "paradigm",
        NodeKind::Sign => "sign",
        NodeKind::Block => "block",
        NodeKind::TraitUse => "trait_use",
        NodeKind::Belongs => "belongs",
        NodeKind::Definition => "definition",
        NodeKind::Slot => "slot",
        NodeKind::SlotMap => "slot_map",
        NodeKind::FeatureDeclaration => "feature_declaration",
        NodeKind::FeatureValue => "feature_value",
        NodeKind::SlotFeatureBinding => "slot_feature_binding",
        NodeKind::RoleDeclaration => "role",
        NodeKind::RoleBinding => "role_binding",
        NodeKind::PhonPart => "phon_part",
        // 全庫都把 `FeatureRule` 與 `Rule` 當同一種處理(見 `sibling_ranks`、
        // `resolve_path_child` 的 `"rule"` 支),故**刻意**共用一個關鍵字。
        NodeKind::Rule | NodeKind::FeatureRule => "rule",
        NodeKind::RuleThenBranch => "then",
        NodeKind::RuleElseBranch => "else",
        NodeKind::PhonStatement => "phon_statement",
        NodeKind::Sense => "sense",
        NodeKind::SenseEdge => "sense_edge",
        NodeKind::PhonBlockNode => "phon_block",
        NodeKind::Application => "application",
        NodeKind::Case => "case",
        NodeKind::CaseBranch => "case_branch",
        NodeKind::Constraint => "constraint",
    }
}

pub(crate) fn parse_selector(value: &str) -> Result<Selector, ReplayError> {
    conlang_observability::trace_entry!("changeset::format::syntax", "parse_selector");
    let value = value.trim();
    if value.starts_with("language.")
        || ((value.starts_with("sign(\"")
            || value.starts_with("trait(\"")
            || value.starts_with("paradigm(\"")
            || value.starts_with("node("))
            && value.contains(")."))
    {
        return Ok(Selector::Path(value.to_owned()));
    }
    if value == "language" {
        return Ok(Selector::Language);
    }
    for (prefix, make) in [
        ("sign(\"", Selector::Sign as fn(String) -> Selector),
        ("trait(\"", Selector::Trait as fn(String) -> Selector),
        ("paradigm(\"", Selector::Paradigm as fn(String) -> Selector),
    ] {
        if let Some(rest) = value.strip_prefix(prefix) {
            let name = rest
                .strip_suffix("\")")
                .ok_or_else(|| ReplayError::Parse(format!("invalid selector {value:?}")))?;
            return Ok(make(name.to_owned()));
        }
    }
    if let Some(inner) = value
        .strip_prefix("node(")
        .and_then(|rest| rest.strip_suffix(')'))
    {
        let (kind, id) = inner
            .split_once(',')
            .ok_or_else(|| ReplayError::Parse(format!("invalid node selector {value:?}")))?;
        let id = id.trim().strip_prefix('@').ok_or_else(|| {
            ReplayError::Parse(format!("stable node selector requires @NodeId: {value:?}"))
        })?;
        let (namespace, ordinal) = split_last_colon(id)?;
        return Ok(Selector::Stable(NodeRef::new(
            NodeId::new(
                conlang_language::IdentityNamespace::Document(namespace.to_owned()),
                ordinal,
            ),
            parse_kind(kind)?,
        )));
    }
    Err(ReplayError::Parse(format!("unknown selector {value:?}")))
}

pub(crate) fn dump_selector(selector: &Selector) -> String {
    conlang_observability::trace_entry!("changeset::format::syntax", "dump_selector");
    match selector {
        Selector::Stable(reference) => format!(
            "node({}, @{})",
            kind_keyword(reference.expected),
            reference.id
        ),
        Selector::Language => "language".to_owned(),
        Selector::Sign(name) => format!("sign(\"{name}\")"),
        Selector::Trait(name) => format!("trait(\"{name}\")"),
        Selector::Paradigm(name) => format!("paradigm(\"{name}\")"),
        Selector::Path(value) => value.clone(),
    }
}

pub(crate) fn split_update_field(value: &str) -> Option<(&str, &str)> {
    let mut square = 0usize;
    let mut round = 0usize;
    let mut split = None;
    for (index, character) in value.char_indices() {
        match character {
            '[' => square += 1,
            ']' => square = square.saturating_sub(1),
            '(' => round += 1,
            ')' => round = round.saturating_sub(1),
            '.' if square == 0 && round == 0 => split = Some(index),
            _ => {}
        }
    }
    split.map(|index| (&value[..index], &value[index + 1..]))
}

pub(crate) fn parse_anchor(value: &str) -> Result<UnresolvedAnchor, ReplayError> {
    conlang_observability::trace_entry!("changeset::format::syntax", "parse_anchor");
    let value = value.trim();
    if value == "start" {
        Ok(UnresolvedAnchor::Start)
    } else if value == "end" {
        Ok(UnresolvedAnchor::End)
    } else if let Some(selector) = value.strip_prefix("before ") {
        Ok(UnresolvedAnchor::Before(parse_selector(selector)?))
    } else if let Some(selector) = value.strip_prefix("after ") {
        Ok(UnresolvedAnchor::After(parse_selector(selector)?))
    } else {
        Err(ReplayError::Parse(format!("invalid anchor {value:?}")))
    }
}

pub(crate) fn unquote_change_value(value: &str) -> String {
    let value = value.trim();
    if value.len() >= 2 && value.starts_with('"') && value.ends_with('"') {
        value[1..value.len() - 1].replace("\\\"", "\"")
    } else {
        value.to_owned()
    }
}

pub(crate) fn parse_statement_body(
    ordinal: u64,
    body: &[String],
) -> Result<UnresolvedStatement, ReplayError> {
    conlang_observability::trace_entry!("changeset::format::syntax", "parse_statement_body");
    // Split the body into operation chunks: a line at indent 0 (after the outer
    // 8-space strip) starts a new operation; deeper block lines belong to the
    // current one. This lets a statement hold several operations (e.g. the
    // per-item inserts a fan-out lowers to) and validate only its final state.
    let mut chunks: Vec<Vec<String>> = Vec::new();
    for line in body {
        if line.chars().next().is_some_and(|c| !c.is_whitespace()) {
            chunks.push(vec![line.clone()]);
        } else {
            chunks
                .last_mut()
                .ok_or_else(|| {
                    ReplayError::Parse(format!(
                        "statement {ordinal} has an indented line before any operation"
                    ))
                })?
                .push(line.clone());
        }
    }
    if chunks.is_empty() {
        return Err(ReplayError::Parse(format!("statement {ordinal} is empty")));
    }
    let operations = chunks
        .iter()
        .map(|chunk| parse_operation(ordinal, chunk))
        .collect::<Result<Vec<_>, _>>()?;
    Ok(UnresolvedStatement {
        ordinal,
        operations,
    })
}

pub(crate) fn parse_operation(
    ordinal: u64,
    body: &[String],
) -> Result<UnresolvedOperation, ReplayError> {
    conlang_observability::trace_entry!("changeset::format::syntax", "parse_operation");
    let first = body
        .first()
        .ok_or_else(|| ReplayError::Parse(format!("statement {ordinal} is empty")))?
        .trim();
    let operation = if let Some(rest) = first.strip_prefix("update ") {
        if let Some(left) = rest.strip_suffix(':') {
            let (selector, field) = split_update_field(left).ok_or_else(|| {
                ReplayError::Parse(format!("update has no field in statement {ordinal}"))
            })?;
            let block = body.iter().skip(1).cloned().collect::<Vec<_>>().join("\n");
            if block.trim().is_empty() {
                return Err(ReplayError::Parse(format!(
                    "update statement {ordinal} has no .lang block"
                )));
            }
            UnresolvedOperation::UpdateBlock {
                selector: parse_selector(selector)?,
                field: field.to_owned(),
                block,
            }
        } else {
            let (left, value) = rest.split_once(" = ").ok_or_else(|| {
                ReplayError::Parse(format!("invalid update in statement {ordinal}"))
            })?;
            let (selector, field) = split_update_field(left).ok_or_else(|| {
                ReplayError::Parse(format!("update has no field in statement {ordinal}"))
            })?;
            UnresolvedOperation::Update {
                selector: parse_selector(selector)?,
                field: field.to_owned(),
                value: unquote_change_value(value),
            }
        }
    } else if let Some(rest) = first.strip_prefix("delete ") {
        UnresolvedOperation::Delete(parse_selector(rest)?)
    } else if let Some(rest) = first.strip_prefix("move ") {
        let joined = body.join(" ");
        let joined = joined.trim();
        let rest = joined.strip_prefix("move ").unwrap_or(rest);
        let (node, tail) = rest.split_once(" to ").ok_or_else(|| {
            ReplayError::Parse(format!("move has no `to` in statement {ordinal}"))
        })?;
        let (parent, anchor) = tail.split_once(" at ").ok_or_else(|| {
            ReplayError::Parse(format!("move has no `at` in statement {ordinal}"))
        })?;
        UnresolvedOperation::Move {
            node: parse_selector(node)?,
            parent: parse_selector(parent)?,
            anchor: parse_anchor(anchor)?,
        }
    } else if let Some(rest) = first.strip_prefix("clone ") {
        let (source, name) = rest.rsplit_once(" as ").ok_or_else(|| {
            ReplayError::Parse(format!("clone has no `as <name>` in statement {ordinal}"))
        })?;
        let name = name.trim();
        if name.is_empty() {
            return Err(ReplayError::Parse(format!(
                "clone has an empty name in statement {ordinal}"
            )));
        }
        UnresolvedOperation::Clone {
            source: parse_selector(source)?,
            name: name.to_owned(),
        }
    } else if let Some(rest) = first.strip_prefix("insert into ") {
        let (target, anchor) = rest
            .strip_suffix(':')
            .unwrap_or(rest)
            .rsplit_once(" at ")
            .ok_or_else(|| {
                ReplayError::Parse(format!("insert has no `at` in statement {ordinal}"))
            })?;
        let block = body.iter().skip(1).cloned().collect::<Vec<_>>().join("\n");
        if block.trim().is_empty() {
            return Err(ReplayError::Parse(format!(
                "insert statement {ordinal} has no .lang block"
            )));
        }
        UnresolvedOperation::InsertBlock {
            target: parse_selector(target)?,
            anchor: parse_anchor(anchor)?,
            block,
        }
    } else if let Some(rest) = first.strip_prefix("insert sign under ") {
        let (parent, anchor) = rest
            .strip_suffix(':')
            .unwrap_or(rest)
            .split_once(" at ")
            .ok_or_else(|| {
                ReplayError::Parse(format!("insert has no `at` in statement {ordinal}"))
            })?;
        let fragment = body.iter().skip(1).cloned().collect::<Vec<_>>().join("\n");
        if fragment.trim().is_empty() {
            return Err(ReplayError::Parse(format!(
                "insert statement {ordinal} has no .lang fragment"
            )));
        }
        UnresolvedOperation::InsertSign {
            parent: parse_selector(parent)?,
            anchor: parse_anchor(anchor)?,
            source: fragment,
        }
    } else if let Some((name, args)) = parse_call_head(first) {
        // 層②③④ 統一呼叫。首個不含 `key:` 的參數是位置參數(通常是 selector)。
        let mut positional = None;
        let mut named = Vec::new();
        for arg in args {
            match split_named_argument(&arg) {
                Some((key, value)) => named.push((key, value)),
                None if positional.is_none() && !arg.is_empty() => positional = Some(arg),
                None if arg.is_empty() => {}
                None => {
                    return Err(ReplayError::Parse(format!(
                        "statement {ordinal}: {name}(…) takes at most one positional argument"
                    )))
                }
            }
        }
        let block = if first.trim_end().ends_with(':') {
            let text = body.iter().skip(1).cloned().collect::<Vec<_>>().join("\n");
            if text.trim().is_empty() {
                return Err(ReplayError::Parse(format!(
                    "statement {ordinal}: {name}(…): has no .lang block"
                )));
            }
            Some(text)
        } else {
            None
        };
        UnresolvedOperation::Call {
            name,
            positional,
            named,
            block,
        }
    } else {
        return Err(ReplayError::Parse(format!(
            "unsupported primitive statement {ordinal}: {first}"
        )));
    };
    Ok(operation)
}

impl UnresolvedChangeSet {
    pub fn parse(source: &str) -> Result<UnresolvedChangeSet, ReplayError> {
        conlang_observability::trace_entry!("changeset::format::syntax", "parse");
        // 三種格式共用 `/* … */` 區塊註解(擁有者 2026-07-12 定案;`#` 在 `.qy`
        // 已被詞界 D19 佔用)。剝除保留換行,行號不漂移。
        let source = conlang_language::parser::strip_comments(source);
        let source = source.as_str();
        let lines = source.lines().collect::<Vec<_>>();
        let header = lines
            .iter()
            .find(|line| !line.trim().is_empty())
            .ok_or_else(|| ReplayError::Parse("empty ChangeSet".to_owned()))?
            .trim();
        let namespace = header
            .strip_prefix("changeset ")
            .and_then(|rest| rest.strip_suffix(':'))
            .ok_or_else(|| ReplayError::Parse("expected `changeset <namespace>:`".to_owned()))?
            .to_owned();
        let mut schema = None;
        let mut base_source = None;
        let mut base_identities = None;
        let mut libraries = Vec::new();
        let mut package_aliases = None;
        let mut donors: Vec<DonorRef> = Vec::new();
        let mut statements = Vec::new();
        let mut index = 1;
        while index < lines.len() {
            let line = lines[index].trim();
            // 注意:`#` 現在是**語句標記**不是註解(註解已統一為 `/* … */`)。
            if line.is_empty() {
                index += 1;
                continue;
            }
            if let Some(value) = line.strip_prefix("schema = ") {
                schema = Some(value.trim().to_owned());
            } else if let Some(value) = line.strip_prefix("base_source = ") {
                base_source = Some(strip_digest(value));
            } else if let Some(value) = line.strip_prefix("base_identities = ") {
                base_identities = Some(strip_digest(value));
            } else if let Some(value) = line.strip_prefix("package_aliases = ") {
                if package_aliases.is_some() {
                    return Err(ReplayError::Parse("duplicate package_aliases lock".into()));
                }
                let digest = strip_digest(value);
                if digest.len() != 64 || !digest.bytes().all(|b| b.is_ascii_hexdigit()) {
                    return Err(ReplayError::Parse("invalid package_aliases digest".into()));
                }
                package_aliases = Some(digest);
            } else if let Some(value) = line.strip_prefix("library ") {
                let (package_version, digest) = value
                    .split_once(' ')
                    .ok_or_else(|| ReplayError::Parse(format!("invalid library lock {line:?}")))?;
                let (package, version) = package_version.rsplit_once('@').ok_or_else(|| {
                    ReplayError::Parse(format!("library lock has no version {line:?}"))
                })?;
                libraries.push(LibraryLock {
                    package: package
                        .parse()
                        .map_err(|error| ReplayError::Parse(format!("{error}")))?,
                    version: version.to_owned(),
                    digest: strip_digest(digest),
                });
            } else if let Some(value) = line.strip_prefix("donor ") {
                let (alias, node) = value.split_once(' ').ok_or_else(|| {
                    ReplayError::Parse(format!("expected `donor <alias> <node-id>` {line:?}"))
                })?;
                let (alias, node) = (alias.trim(), node.trim());
                if alias.is_empty() || node.is_empty() || node.contains(' ') {
                    return Err(ReplayError::Parse(format!("malformed donor {line:?}")));
                }
                // 別名在檔案內必須唯一——同名兩次會讓 body 的引用**指向哪一個是任意的**,
                // 而那是靜默的:結果照樣算得出來,只是取錯了語言。
                if donors.iter().any(|donor| donor.alias == alias) {
                    return Err(ReplayError::Parse(format!(
                        "duplicate donor alias {alias:?}"
                    )));
                }
                donors.push(DonorRef {
                    alias: alias.to_owned(),
                    node: node.to_owned(),
                });
            } else if let Some(value) = line
                // `#N:` 為 canonical;`statement N:` 為舊形,仍接受(dump 排新形,
                // 非 canonical 正規化為不動點——與 `.lang` 的 `=`→`:` 同一作法)。
                .strip_prefix('#')
                .or_else(|| line.strip_prefix("statement "))
                .and_then(|value| value.strip_suffix(':'))
            {
                let ordinal = value.parse().map_err(|_| {
                    ReplayError::Parse(format!("invalid statement ordinal {value:?}"))
                })?;
                let mut body = Vec::new();
                index += 1;
                while index < lines.len() {
                    let candidate = lines[index];
                    // 下一句的標記結束本句 body——兩種寫法都要認,否則 `#1:` 會被
                    // 吞進前一句的 insert block。
                    let trimmed = candidate.trim();
                    if trimmed.starts_with("statement ")
                        || (trimmed.starts_with('#') && trimmed.ends_with(':'))
                    {
                        index -= 1;
                        break;
                    }
                    if !candidate.trim().is_empty() {
                        body.push(
                            candidate
                                .strip_prefix("        ")
                                .unwrap_or(candidate)
                                .to_owned(),
                        );
                    }
                    index += 1;
                }
                statements.push(parse_statement_body(ordinal, &body)?);
            } else {
                return Err(ReplayError::Parse(format!(
                    "unknown ChangeSet line {line:?}"
                )));
            }
            index += 1;
        }
        let schema = schema.ok_or_else(|| ReplayError::Parse("missing schema".to_owned()))?;
        if schema != CHANGESET_SCHEMA_V1 {
            return Err(ReplayError::Schema(schema));
        }
        statements.sort_by_key(|statement| statement.ordinal);
        if statements
            .windows(2)
            .any(|pair| pair[0].ordinal == pair[1].ordinal)
        {
            return Err(ReplayError::Parse(
                "statement ordinals must be unique".to_owned(),
            ));
        }
        libraries.sort_by(|left, right| {
            package_lock_order_key(&left.package).cmp(&package_lock_order_key(&right.package))
        });
        Ok(UnresolvedChangeSet {
            schema,
            namespace,
            base_source: base_source
                .ok_or_else(|| ReplayError::Parse("missing base_source".to_owned()))?,
            base_identities: base_identities
                .ok_or_else(|| ReplayError::Parse("missing base_identities".to_owned()))?,
            libraries,
            package_aliases,
            donors,
            statements,
        })
    }
}
