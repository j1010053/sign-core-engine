//! Debug this module with `CONLANG_LOG=language::parser=debug`; logs go to the host subscriber.
#![allow(clippy::doc_lazy_continuation)]
//! Language parser(步驟 9 + I22 語法重設計):`.lang` 原文 → [`Language`]。
//!
//! **colon + 縮排**風格(貼合 tshiatun/Lexurgy;取代 `{ }`)。統一 body 語法
//! (I22/V3):`sign`/`trait`/`global trait`/`paradigm` 容器頭 `Name:` 後縮排 body；
//! trait/sign 共用 body 語法，Paradigm 則固定使用 bundle case。
//! **trait 與 sign 完全相同**——
//! - `belongs X`(分類,維度中立單一樹,P38 v0.2);
//! - `Name[n]`(macro 引用,P5/P27);`==`(block 邊界);
//! - **維度區塊** `syn:` / `phon:` / `sem:` / `prag:`,內縮為該維內容:
//!   - `syn:` 下 `slots:` → slot 行(`name [Filler]` 尾綴 `?` = optional,I21)，
//!     `slot_features:` → `TARGET.FEATURE = VALUE`（literal 或 frozen
//!     `$slot.SOURCE.syn.FEATURE`）；`map SLOT OP [ARG]` → typed slot mapping；
//!     `path = value` → Def `syn.path`;
//!   - `phon:` 下 `/…/` → Def `phon`(UR/模板);其餘行 → phon 規則(`=>`/dsl 動詞;
//!     尾綴 `@stage`,`else` 續行掛前一規則,P22);
//!   - 各維 lhs 共用 Path 文法(`.`/`[key]`/`~tier`)。
//! - `distribution:`(縮排 `key = value`)為 language 級語句。
//! dsl 域宣告(Feature/Symbol/Class/Melody/Spell-out/Parse…)= 首個 language 頭
//! 之前的 verbatim 行(裁決 1)。id 依文件序決定性再生(I15-b/P26)。
//! **`/* … */` 區塊註解**(貼合 tshiatun dsl)可出現於任意位置(檔首/檔中/行尾/
//! 跨行),解析前剝除(保留行號);canonical 不保留(IR dump 慣例)。
//!
//! round-trip:對 canonical 輸入,`parse(src).dump() == src`(P21)。

use crate::path::parse_path;
use crate::reference;
use crate::{
    BinaryConstraint, Block, CaseBranch, CaseCondition, CaseSelection, ConstraintPredicate, Def,
    Dim, Expression, ExpressionType, FeatureDecl, FeatureExpression, FeatureValue, Language,
    PhonBlock, Realization, RoleBinding, RoleDecl, RoleExpression, Rule, SignApplication,
    SignArgument, SignArgumentValue, SignExpression, SignItem, SignProjection, Slot,
    SlotConstraint, SlotFeatureBinding, SlotMapOp, SourceLocation, Stage, TraitDef, TypedCase,
};

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[error("parse error at line {line}: {msg}")]
pub struct ParseError {
    pub line: usize,
    pub msg: String,
}

fn err(line: usize, msg: impl Into<String>) -> ParseError {
    ParseError {
        line,
        msg: msg.into(),
    }
}

/// 一行:行號、縮排空格數、去空白內容。
#[derive(Clone)]
struct Line {
    no: usize,
    indent: usize,
    text: String,
}

fn indent_of(raw: &str) -> usize {
    raw.chars().take_while(|c| *c == ' ').count()
}

/// 容器頭 `<kw> Name:` 或 `<kw> Name<P1, P2>:` → (kw, name_with_params)?
///
/// name 部分可能帶角括號(P76 泛型 trait);呼叫端負責用
/// [`split_type_params`] 拆出 base name 與參數列表。
fn container_head(text: &str) -> Option<(&'static str, &str)> {
    let text = text.strip_prefix("export ").unwrap_or(text);
    for kw in ["global trait", "marker trait", "trait", "paradigm", "sign"] {
        if let Some(rest) = text
            .strip_prefix(kw)
            .and_then(|rest| rest.strip_prefix(' '))
        {
            if let Some(name) = rest.strip_suffix(':') {
                let name = name.trim();
                if name.is_empty() {
                    continue;
                }
                let base = match name.find('<') {
                    Some(pos) => &name[..pos],
                    None => name,
                };
                if symbol_ok(base) {
                    return Some((kw, name));
                }
            }
        }
    }
    None
}

/// P76:`Name<P1: Bound, P2>` → (base_name, params)。
/// 無角括號時回傳空列表。
fn split_type_params(
    name: &str,
    line: usize,
) -> Result<(&str, Vec<crate::TraitTypeParam>), ParseError> {
    let Some(open) = name.find('<') else {
        return Ok((name, vec![]));
    };
    let base = &name[..open];
    let rest = &name[open + 1..];
    let Some(inside) = rest.strip_suffix('>') else {
        return Err(err(line, "unclosed `<` in type parameter list"));
    };
    if inside.trim().is_empty() {
        return Err(err(line, "empty type parameter"));
    }
    Ok((base, parse_trait_type_param_list_at(inside, line)?))
}

/// 解析不含角括號的 trait 型別參數清單；空字串表示清除全部參數。
///
/// `.lang` 宣告與 `.chg` 的 `type_params` update 共用這個入口，避免兩套
/// `name: Bound` 文法各自漂移。
pub fn parse_trait_type_param_list(value: &str) -> Result<Vec<crate::TraitTypeParam>, ParseError> {
    conlang_observability::trace_entry!("language::parser", "parse_trait_type_param_list");
    if value.trim().is_empty() {
        return Ok(Vec::new());
    }
    parse_trait_type_param_list_at(value, 1)
}

fn parse_trait_type_param_list_at(
    inside: &str,
    line: usize,
) -> Result<Vec<crate::TraitTypeParam>, ParseError> {
    let mut params = Vec::new();
    for part in crate::type_ref::comma_parts(inside) {
        let part = part.trim();
        if part.is_empty() {
            return Err(err(line, "empty type parameter"));
        }
        if let Some((pname, bound)) = part.split_once(':') {
            let pname = pname.trim();
            let bound = bound.trim();
            if !ident_ok(pname) {
                return Err(err(line, format!("invalid type parameter name `{pname}`")));
            }
            if crate::type_ref::TypeRef::parse(bound).is_err() {
                return Err(err(line, format!("invalid bound `{bound}`")));
            }
            params.push(crate::TraitTypeParam {
                name: pname.to_owned(),
                bound: Some(bound.to_owned()),
            });
        } else {
            if !ident_ok(part) {
                return Err(err(line, format!("invalid type parameter name `{part}`")));
            }
            params.push(crate::TraitTypeParam {
                name: part.to_owned(),
                bound: None,
            });
        }
    }
    Ok(params)
}

/// P76:`belongs Name<Arg1, Arg2>` → (name, args)。
fn split_type_args(full: &str, line: usize) -> Result<(String, Vec<String>), ParseError> {
    crate::type_ref::TypeRef::parse(full)
        .map(|reference| reference.split_mount())
        .map_err(|message| err(line, message))
}

fn is_language_head(text: &str) -> bool {
    text == "distribution:" || container_head(text).is_some()
}

fn split_arguments(source: &str, line: usize) -> Result<Vec<&str>, ParseError> {
    let mut depth = 0usize;
    let mut start = 0usize;
    let mut output = Vec::new();
    for (index, character) in source.char_indices() {
        match character {
            '(' | '{' | '<' => depth += 1,
            ')' | '}' | '>' => {
                if depth == 0 {
                    return Err(err(line, "unbalanced application argument"));
                }
                depth -= 1;
            }
            ',' if depth == 0 => {
                output.push(source[start..index].trim());
                start = index + 1;
            }
            _ => {}
        }
    }
    if depth != 0 {
        return Err(err(line, "unbalanced application argument"));
    }
    if !source.trim().is_empty() {
        output.push(source[start..].trim());
    }
    Ok(output)
}

fn parse_argument_value(source: &str, line: usize) -> Result<SignArgumentValue, ParseError> {
    let value = source
        .trim()
        .strip_prefix('{')
        .and_then(|value| value.strip_suffix('}'))
        .unwrap_or(source.trim())
        .trim();
    // 實參是「只有主體、沒有維度也沒有路徑」的引用:`$self` / `$slot.n` / `n`。
    // 解析不出來就是巢狀 application。
    if let Ok(read) = reference::parse(&reference::SUBJECT_ONLY, value) {
        return Ok(match read.subject {
            reference::Subject::SelfSign => SignArgumentValue::SelfSign,
            reference::Subject::Slot(name) => SignArgumentValue::Slot(name),
            // `SUBJECT_ONLY` 不允許具名綁定,故此臂不可達。
            reference::Subject::Binding(_) => unreachable!("SUBJECT_ONLY forbids bindings"),
        });
    }
    parse_sign_application(value, line)
        .map(Box::new)
        .map(SignArgumentValue::Application)
}

/// Only split bindings at depth zero; `=` in a type argument belongs to that type.
fn split_top_level_binding<'a>(
    argument: &'a str,
    separators: &[char],
) -> Option<(&'a str, &'a str)> {
    let mut depth = 0usize;
    for (index, character) in argument.char_indices() {
        match character {
            '(' | '{' | '[' | '<' => depth += 1,
            ')' | '}' | ']' | '>' => depth = depth.saturating_sub(1),
            separator if depth == 0 && separators.contains(&separator) => {
                return Some((
                    &argument[..index],
                    &argument[index + separator.len_utf8()..],
                ))
            }
            _ => {}
        }
    }
    None
}

fn parse_sign_application(source: &str, line: usize) -> Result<SignApplication, ParseError> {
    // Split the final postfix call, keeping the preceding application as a value.
    let source = source.trim();
    if !source.ends_with(')') {
        return Err(err(line, "Sign application must end with `)`"));
    }
    let mut depth = 0usize;
    let mut open = None;
    for (index, character) in source.char_indices().rev() {
        match character {
            ')' => depth += 1,
            '(' => {
                depth = depth
                    .checked_sub(1)
                    .ok_or_else(|| err(line, "unbalanced application"))?;
                if depth == 0 {
                    open = Some(index);
                    break;
                }
            }
            _ => {}
        }
    }
    let open = open.ok_or_else(|| err(line, "expected a Sign application `name(...)`"))?;
    let arguments = &source[open + 1..source.len() - 1];
    let target = source[..open].trim();
    let callee = if target.starts_with('$') && !target.ends_with(')') {
        let value = parse_argument_value(target, line)?;
        crate::SignCallee::Value(value)
    } else if target.ends_with(')') {
        crate::SignCallee::Value(SignArgumentValue::Application(Box::new(
            parse_sign_application(target, line)?,
        )))
    } else {
        if crate::type_ref::TypeRef::parse(target).is_err() {
            return Err(err(
                line,
                "Sign application callee must be a name or Sign value",
            ));
        }
        crate::SignCallee::Named(target.to_owned())
    };
    let mut parsed = Vec::new();
    for argument in split_arguments(arguments, line)? {
        // 具名引數 `slot: value`(步驟 15c:層②③④ 的呼叫與此處 sign 引用統一
        // 用 `key: value`)。`=` 為舊寫法,仍接受以免既有檔案失效。
        // **必須只在頂層切**:巢狀 application(`Outer(v: Wrap(v: {$self}))`)
        // 內層的分隔符不屬於這一層。
        let (name, value) = match split_top_level_binding(argument, &[':', '=']) {
            Some((name, value)) if ident_ok(name.trim()) => (Some(name.trim().to_owned()), value),
            Some(_) => return Err(err(line, "named argument must name a slot")),
            None => (None, argument),
        };
        parsed.push(SignArgument {
            name,
            value: parse_argument_value(value, line)?,
        });
    }
    Ok(SignApplication {
        callee,
        arguments: parsed,
        source: SourceLocation::line(line),
    })
}

/// Parse one standalone callable application using the same grammar as a
/// `.lang` Sign-valued expression. Changeset and other authoring surfaces use
/// this entry point so nested/named argument syntax has one parser.
pub fn parse_sign_application_source(source: &str) -> Result<SignApplication, ParseError> {
    conlang_observability::trace_entry!("language::parser", "parse_sign_application_source");
    parse_sign_application(source.trim(), 0)
}

/// Parse the editable surface of one case-branch condition. Bundle arity is
/// checked again against its owning case during document validation.
pub fn parse_case_condition_source(source: &str) -> Result<CaseCondition, ParseError> {
    conlang_observability::trace_entry!("language::parser", "parse_case_condition_source");
    let source = source.trim();
    if source == "base" {
        return Ok(CaseCondition::Base);
    }
    if source == "else" {
        return Ok(CaseCondition::Else);
    }
    if source.starts_with('[') {
        let inner = source
            .strip_prefix('[')
            .and_then(|value| value.strip_suffix(']'))
            .ok_or_else(|| err(0, "bundle condition must be `[value, ...]`"))?;
        let arity = if inner.trim().is_empty() {
            0
        } else {
            inner.split(',').count()
        };
        return parse_bundle_match_values(source, arity, 0).map(CaseCondition::Bundle);
    }
    if let Some(value) = source.strip_prefix("==") {
        let value = value.trim();
        if value.is_empty() {
            return Err(err(0, "case equality condition requires a value"));
        }
        return Ok(CaseCondition::Equals(value.to_owned()));
    }
    if source.is_empty() {
        return Err(err(0, "case condition cannot be empty"));
    }
    Ok(CaseCondition::Guard(source.to_owned()))
}

fn parse_expression(
    source: &str,
    expected: &ExpressionType,
    line: usize,
) -> Result<Expression, ParseError> {
    let source = source.trim();
    if source == "$self" && matches!(expected, ExpressionType::SignContext) {
        return Ok(Expression::SelfSign);
    }
    if matches!(expected, ExpressionType::PhonContext)
        && source.starts_with('/')
        && source.ends_with('/')
    {
        if let Some(inner) = source
            .strip_prefix("/{")
            .and_then(|value| value.strip_suffix("}/"))
            .and_then(|value| value.strip_suffix(".phon.ret"))
        {
            return Ok(Expression::PhonInterpolation(parse_sign_application(
                inner, line,
            )?));
        }
        return Ok(Expression::PhonTemplate(source.to_owned()));
    }
    for (suffix, dimension) in [
        (".phon.ret", SignProjection::Phon),
        (".syn.ret", SignProjection::Syn),
        (".sem.ret", SignProjection::Sem),
        (".prag.ret", SignProjection::Prag),
    ] {
        if let Some(value) = source.strip_suffix(suffix) {
            let expression = Expression::SignApplication(parse_sign_application(value, line)?);
            return Ok(Expression::Projection {
                value: Box::new(expression),
                dimension,
            });
        }
    }
    if source.contains('(') {
        return Ok(Expression::SignApplication(parse_sign_application(
            source, line,
        )?));
    }
    if matches!(expected, ExpressionType::Feature { .. }) && ident_ok(source) {
        return Ok(Expression::EnumValue(source.to_owned()));
    }
    if matches!(expected, ExpressionType::Role { .. }) {
        if let Some(slot) = source
            .strip_prefix('{')
            .and_then(|value| value.strip_suffix('}'))
            .and_then(|inner| reference::parse(&reference::SUBJECT_ONLY, inner).ok())
            .and_then(|read| read.slot().map(str::to_owned))
        {
            {
                return Ok(Expression::Slot(slot));
            }
        }
    }
    Err(err(
        line,
        format!("expression {source:?} does not have the expected {expected:?} type"),
    ))
}

fn is_context_head(source: &str) -> bool {
    source == "case:"
        || source == "when:"
        || ((source.starts_with("case ") || source.starts_with("when ")) && source.ends_with(':'))
}

fn parse_bundle_match_features(source: &str, line: usize) -> Result<Vec<String>, ParseError> {
    let Some(inner) = source
        .trim()
        .strip_prefix('[')
        .and_then(|value| value.strip_suffix(']'))
    else {
        return Err(err(
            line,
            "bundle match header must be `[dim.feature, ...]`",
        ));
    };
    let raw = split_arguments(inner, line)?;
    if raw.is_empty() {
        return Err(err(line, "bundle match must declare at least one feature"));
    }
    let mut features = Vec::with_capacity(raw.len());
    for feature in raw {
        let Some((dimension, name)) = feature.split_once('.') else {
            return Err(err(
                line,
                format!("bundle match feature {feature:?} must be `dim.feature`"),
            ));
        };
        let Some(dimension) = Dim::parse(dimension) else {
            return Err(err(
                line,
                format!("bundle match feature {feature:?} has an unknown dimension"),
            ));
        };
        if !ident_ok(name) || name.contains('.') {
            return Err(err(
                line,
                format!("bundle match feature {feature:?} must name one typed feature"),
            ));
        }
        let normalized = format!("{}.{name}", dimension.keyword());
        if features.contains(&normalized) {
            return Err(err(
                line,
                format!("bundle match declares {normalized:?} more than once"),
            ));
        }
        features.push(normalized);
    }
    Ok(features)
}

fn parse_bundle_match_values(
    source: &str,
    arity: usize,
    line: usize,
) -> Result<Vec<Option<String>>, ParseError> {
    let Some(inner) = source
        .trim()
        .strip_prefix('[')
        .and_then(|value| value.strip_suffix(']'))
    else {
        return Err(err(line, "bundle match branch must be `[value, _, ...]:`"));
    };
    let raw = split_arguments(inner, line)?;
    if raw.len() != arity {
        return Err(err(
            line,
            format!(
                "bundle match branch has {} value(s), but its header declares {arity} feature(s)",
                raw.len()
            ),
        ));
    }
    raw.into_iter()
        .map(|value| {
            if value == "_" {
                Ok(None)
            } else if ident_ok(value) {
                Ok(Some(value.to_owned()))
            } else {
                Err(err(
                    line,
                    format!("bundle match value {value:?} must be an enum value or `_`"),
                ))
            }
        })
        .collect()
}

/// `when:`(`CaseSelection::Accumulate`)可否出現在此 context。
///
/// **與 [`context_dim`] 是兩個獨立閘門**:那個決定「分支 body 能不能寫成片段」,
/// 這個只決定「累積語意合不合法」。P93 讓 phon 分支可帶 body(見 `context_dim`),
/// 但**不**連帶開放 `when:`——多分支各自貢獻規則、全部套用是另一套語意
/// (PFM 的 rule block),必須刻意裁定,不得當作 P93 的副產品滑進來。
fn is_fragment_context(expected: &ExpressionType) -> bool {
    matches!(
        expected,
        ExpressionType::SignContext
            | ExpressionType::SynContext
            | ExpressionType::SemContext
            | ExpressionType::PragContext
    )
}

fn dim_context(dim: Dim) -> ExpressionType {
    match dim {
        Dim::Syn => ExpressionType::SynContext,
        Dim::Sem => ExpressionType::SemContext,
        Dim::Prag => ExpressionType::PragContext,
        Dim::Phon => ExpressionType::PhonContext,
    }
}

/// 分支 body 能寫成哪個維度的片段。
///
/// **P93:phon 加入**。此前 phon 被排除,理由是「Phon uses its existing pure-template
/// representation instead of Sign items」——realization 分支只能是一個完整模板。
/// 加上規則分支後那個理由失效:分支 body 就是一個 `phon:` 區塊的 body(深層模板 +
/// 若干規則),故直接復用 phon block body 的解析器,**零新文法**。
fn context_dim(expected: &ExpressionType) -> Option<Dim> {
    match expected {
        ExpressionType::SynContext => Some(Dim::Syn),
        ExpressionType::SemContext => Some(Dim::Sem),
        ExpressionType::PragContext => Some(Dim::Prag),
        ExpressionType::PhonContext => Some(Dim::Phon),
        _ => None,
    }
}

fn parse_dim_fragment(
    lang: &mut Language,
    body: &[Line],
    dim: Dim,
) -> Result<Vec<SignItem>, ParseError> {
    let first = body
        .first()
        .ok_or_else(|| err(0, "dimension context fragment is empty"))?;
    let mut wrapped = Vec::with_capacity(body.len() + 1);
    wrapped.push(Line {
        no: first.no,
        indent: first.indent.saturating_sub(1),
        text: format!("{}:", dim.keyword()),
    });
    wrapped.extend(body.iter().cloned());
    Ok(parse_body(lang, &wrapped)?
        .into_iter()
        .flat_map(|block| block.items)
        .collect())
}

fn parse_typed_case(
    lang: &mut Language,
    body: &[Line],
    start: usize,
    expected: ExpressionType,
) -> Result<(TypedCase, usize), ParseError> {
    let head = &body[start];
    let (selection, case_head) = if let Some(rest) = head.text.strip_prefix("case") {
        (CaseSelection::FirstMatch, rest)
    } else if let Some(rest) = head.text.strip_prefix("when") {
        (CaseSelection::Accumulate, rest)
    } else {
        return Err(err(
            head.no,
            "internal context parser called on a non-case/when line",
        ));
    };
    if selection == CaseSelection::Accumulate && !is_fragment_context(&expected) {
        return Err(err(
            head.no,
            "`when:` is only valid in SignContext, SynContext, SemContext, or PragContext",
        ));
    }
    let Some(scrutinee) = case_head.strip_suffix(':') else {
        return Err(err(head.no, "case header must end with `:`"));
    };
    let (scrutinee, case_name) = split_name_suffix(scrutinee);
    let case_name = validate_label(case_name, head.no)?;
    let match_features = if scrutinee.trim().starts_with('[') {
        parse_bundle_match_features(scrutinee, head.no)?
    } else {
        Vec::new()
    };
    // `case <slot>.phon:` 已移除(2026-08-17)。它的 `.phon` 不讀音——執行期比的是
    // filler 的**範疇**,`.phon` 只是個字面標記,故名實不符;而且整個 case 共用一個
    // scrutinee,強迫所有分支討論同一個槽。guard 分支 `$slot.<name> == [Category]:`
    // 表達力嚴格更強(每支可測不同對象、可 `&&`),且 `[...]` 明示這是範疇測試。
    //
    // **拒絕而非忽略**:比照舊 `schema conlang.lang/v2` 標頭的處置——留著一個
    // 名實不符的形式,作者會以為它在讀音韻。本專案未發布,無既有檔案需相容。
    if match_features.is_empty() {
        if let Some((slot, "phon")) = scrutinee
            .trim()
            .strip_prefix("$self.")
            .unwrap_or(scrutinee.trim())
            .split_once('.')
        {
            return Err(err(
                head.no,
                format!(
                    "`case {slot}.phon:` was removed — it tested the filler's category, not its \
                     phonology. Use guard branches instead: `$slot.{slot} == [Category]:`"
                ),
            ));
        }
    }
    let scrutinee =
        (match_features.is_empty() && !scrutinee.is_empty()).then(|| scrutinee.to_owned());
    let mut index = start + 1;
    while index < body.len() && body[index].text.is_empty() {
        index += 1;
    }
    if index >= body.len() || body[index].indent <= head.indent {
        return Err(err(head.no, "case requires at least one branch"));
    }
    let branch_indent = body[index].indent;
    let mut branches = Vec::new();
    let mut saw_fallback = false;
    while index < body.len() && body[index].indent > head.indent {
        if body[index].text.is_empty() {
            index += 1;
            continue;
        }
        let branch = &body[index];
        if branch.indent != branch_indent {
            return Err(err(branch.no, "case branch has inconsistent indentation"));
        }
        let Some((label, inline_result)) = branch.text.split_once(':') else {
            return Err(err(branch.no, "case branch header must contain `:`"));
        };
        let (label, branch_name) = split_name_suffix(label);
        let branch_name = validate_label(branch_name, branch.no)?;
        let is_base = matches!(label, "base" | "Base");
        let is_else = matches!(label, "else" | "Else");
        if saw_fallback && !(is_base || is_else) {
            return Err(err(
                branch.no,
                match selection {
                    CaseSelection::FirstMatch => "case branch cannot follow `base`",
                    CaseSelection::Accumulate => "when branch cannot follow `else`",
                },
            ));
        }
        let condition = if is_base || is_else {
            match (selection, is_base, is_else) {
                (CaseSelection::FirstMatch, false, true) => {
                    return Err(err(
                        branch.no,
                        "`case` uses `base:`, not `else:`; `else:` belongs to `when`",
                    ));
                }
                (CaseSelection::Accumulate, true, false) => {
                    return Err(err(
                        branch.no,
                        "`when` uses `else:`, not `base:`; `base:` belongs to `case`",
                    ));
                }
                _ => {}
            }
            if saw_fallback {
                return Err(err(
                    branch.no,
                    match selection {
                        CaseSelection::FirstMatch => "case may contain only one `base` branch",
                        CaseSelection::Accumulate => "when may contain only one `else` branch",
                    },
                ));
            }
            saw_fallback = true;
            match selection {
                CaseSelection::FirstMatch => CaseCondition::Base,
                CaseSelection::Accumulate => CaseCondition::Else,
            }
        } else if !match_features.is_empty() {
            CaseCondition::Bundle(parse_bundle_match_values(
                label,
                match_features.len(),
                branch.no,
            )?)
        } else if scrutinee.is_some() {
            let Some(value) = label.strip_prefix("==") else {
                return Err(err(
                    branch.no,
                    match selection {
                        CaseSelection::FirstMatch => {
                            "scrutinee case branch must be `== VALUE:` or `base:`"
                        }
                        CaseSelection::Accumulate => {
                            "scrutinee when branch must be `== VALUE:` or `else:`"
                        }
                    },
                ));
            };
            CaseCondition::Equals(value.trim().to_owned())
        } else {
            CaseCondition::Guard(label.to_owned())
        };
        let inline_result = inline_result.trim();
        index += 1;
        while index < body.len() && body[index].text.is_empty() {
            index += 1;
        }
        let has_nested_result = index < body.len() && body[index].indent > branch_indent;
        if inline_result.is_empty()
            && !has_nested_result
            && !matches!(condition, CaseCondition::Base)
        {
            return Err(err(branch.no, "case branch requires a result expression"));
        }
        let result_line = has_nested_result.then(|| &body[index]);
        let branch_body_start = index;
        let mut branch_body_end = index;
        while branch_body_end < body.len() && body[branch_body_end].indent > branch_indent {
            branch_body_end += 1;
        }
        let branch_body_lines = body[branch_body_start..branch_body_end]
            .iter()
            .filter(|line| !line.text.is_empty())
            .count();
        // P93:phon 分支 body = phon block body(深層模板 + 若干規則),**模板一律**
        // 存成 fragment,單行也是。
        //
        // 曾讓單行 `/…/` 留在純量 `PhonTemplate`,但那使同一件事有兩種節點結構:
        // 純量不產生節點(`enumerate_expression_node` 的 `_ => {}`),fragment 的
        // items 各是節點。於是刪掉 `(模板, [規則])` 的規則時,重新解析的 canonical
        // 塌陷成純量、manifest 卻還記著 `Items(0)` → `ShapeMismatch`。統一表示換來
        // 編輯下的穩定,代價是 `base_identities` 變動一次。
        //
        // **但只統一模板**。`PhonInterpolation` / `Projection` 帶著結構化的
        // `SignApplication`(遞迴套用另一個構式要用),壓成 phon 區塊的 Def 字串會
        // 讓那個結構消失。它們沒有「模板 + 規則」的形狀,也就沒有上述塌陷問題。
        let phon_structured = if inline_result.is_empty()
            && matches!(expected, ExpressionType::PhonContext)
            && selection == CaseSelection::FirstMatch
            && branch_body_lines == 1
        {
            let result_line = result_line.expect("one nested line was counted");
            match parse_expression(&result_line.text, &expected, result_line.no) {
                Ok(Expression::PhonTemplate(_)) => None,
                Ok(structured) => Some(structured),
                // 改寫規則不是 `parse_expression` 認得的形狀,交給 fragment 路徑。
                // 其餘解析失敗一律照舊拒絕——表示統一不該連帶把嚴格性放掉,不然
                // 畸形的 application 引數與裸 trait 名會被當成 phon block body。
                Err(error) => {
                    if result_line.text.contains("=>") {
                        None
                    } else {
                        return Err(error);
                    }
                }
            }
        } else {
            None
        };
        let phon_rule_body = matches!(expected, ExpressionType::PhonContext);
        let scalar_result = if !inline_result.is_empty() {
            if selection == CaseSelection::Accumulate {
                return Err(err(
                    branch.no,
                    "`when` branches return context fragments and cannot use an inline result",
                ));
            }
            Some(parse_expression(inline_result, &expected, branch.no)?)
        } else if has_nested_result && selection == CaseSelection::FirstMatch && !phon_rule_body {
            let result_line = result_line.expect("non-base branch has a nested result");
            parse_expression(&result_line.text, &expected, result_line.no).ok()
        } else {
            phon_structured
        };
        let result = if inline_result.is_empty()
            && !has_nested_result
            && matches!(condition, CaseCondition::Base)
        {
            Expression::ImplicitBase
        } else if inline_result.is_empty()
            && is_context_head(&result_line.expect("nested result").text)
        {
            let (nested, next) = parse_typed_case(lang, body, index, expected.clone())?;
            index = next;
            Expression::Case(Box::new(nested))
        } else if let Some(result) = scalar_result {
            if inline_result.is_empty() {
                index += 1;
            }
            result
        } else if matches!(expected, ExpressionType::SignContext) {
            let blocks = parse_body(lang, &body[branch_body_start..branch_body_end])?;
            let items = blocks
                .into_iter()
                .flat_map(|block| block.items)
                .collect::<Vec<_>>();
            if items.is_empty() {
                return Err(err(
                    result_line.expect("fragment has a nested line").no,
                    "SignContext fragment must contain at least one Sign item",
                ));
            }
            index = branch_body_end;
            Expression::SignFragment(items)
        } else if let Some(dim) = context_dim(&expected) {
            let items = parse_dim_fragment(lang, &body[branch_body_start..branch_body_end], dim)?;
            if items.is_empty() {
                return Err(err(
                    result_line.expect("fragment has a nested line").no,
                    format!("{expected:?} fragment must contain at least one item"),
                ));
            }
            index = branch_body_end;
            Expression::DimFragment { dim, items }
        } else {
            return Err(err(
                result_line.expect("invalid branch has a nested line").no,
                format!("case branch does not contain an expression accepted by <{expected:?}>"),
            ));
        };
        let mut belongs = Vec::new();
        while index < body.len() && body[index].indent > branch_indent {
            let line = &body[index];
            if line.text.is_empty() {
                index += 1;
                continue;
            }
            let Some((category, args)) = belongs_target(&line.text, line.no)? else {
                return Err(err(
                    line.no,
                    "only `belongs` may follow a Sign branch result",
                ));
            };
            if !matches!(expected, ExpressionType::SignContext) {
                return Err(err(
                    line.no,
                    "`belongs` is only valid in a case branch whose result type is Sign",
                ));
            }
            belongs.push(
                crate::type_ref::TypeRef::mount(&category, &args)
                    .map_err(|m| err(line.no, m))?
                    .to_string(),
            );
            index += 1;
        }
        branches.push(CaseBranch {
            condition,
            result,
            belongs,
            name: branch_name,
            source: SourceLocation::line(branch.no),
        });
    }
    Ok((
        TypedCase {
            selection,
            expected,
            scrutinee,
            match_features,
            name: case_name,
            branches,
            source: SourceLocation::line(head.no),
        },
        index,
    ))
}

fn parse_constraint(source: &str, line: usize) -> Result<BinaryConstraint, ParseError> {
    let Some(open) = source.find('(') else {
        return Err(err(line, "constraint must be `predicate(left, right)`"));
    };
    let Some(arguments) = source[open + 1..].strip_suffix(')') else {
        return Err(err(line, "constraint must end with `)`"));
    };
    let predicate = match source[..open].trim() {
        "equal" | "unify" => ConstraintPredicate::Equal,
        "before" => ConstraintPredicate::Before,
        "adjacent" => ConstraintPredicate::Adjacent,
        other => return Err(err(line, format!("unknown constraint predicate {other:?}"))),
    };
    let arguments = split_arguments(arguments, line)?;
    if arguments.len() != 2 || arguments.iter().any(|argument| argument.is_empty()) {
        return Err(err(line, "binary constraint requires exactly two operands"));
    }
    Ok(BinaryConstraint {
        predicate,
        left: arguments[0].to_owned(),
        right: arguments[1].to_owned(),
        source: SourceLocation::line(line),
    })
}

/// trait 引用?回傳 (name, block):`None` = 整個 trait(裸 `Name` 或 `Name[]`)、
/// `Some(n)` = `Name[n]`(0 起算)。
fn trait_use(l: &str) -> Option<(String, Option<u32>)> {
    match l.find('[') {
        // 裸 `Name` = 整個 trait
        None => crate::type_ref::TypeRef::parse(l)
            .is_ok()
            .then(|| (l.to_owned(), None)),
        Some(open) => {
            let name = &l[..open];
            if crate::type_ref::TypeRef::parse(name).is_err() {
                return None;
            }
            let inside = l[open + 1..].strip_suffix(']')?.trim();
            if inside.is_empty() {
                Some((name.to_owned(), None)) // `Name[]` = 整個 trait
            } else {
                Some((name.to_owned(), Some(inside.parse().ok()?)))
            }
        }
    }
}

fn ident_ok(s: &str) -> bool {
    !s.is_empty()
        && !s.contains(char::is_whitespace)
        && s.chars()
            .all(|c| c.is_alphanumeric() || c == '_' || c == '-')
}

/// A symbol reference may be qualified; slot/feature/parameter names may not.
pub(crate) fn symbol_ok(s: &str) -> bool {
    !s.is_empty() && s.split('.').all(ident_ok)
}

/// `belongs Name` 或 `belongs Name<Arg1, Arg2>`(P76)。
fn belongs_target(l: &str, line: usize) -> Result<Option<(String, Vec<String>)>, ParseError> {
    let Some(rest) = l.strip_prefix("belongs ") else {
        return Ok(None);
    };
    let full = rest.trim();
    if full.is_empty() {
        return Err(err(line, "`belongs` expects a trait name"));
    }
    let (name, args) = split_type_args(full, line)?;
    if crate::type_ref::TypeRef::parse(&name).is_err() {
        return Err(err(line, "`belongs` expects a single trait name"));
    }
    Ok(Some((name, args)))
}

/// `name [Filler]` (+ optional `?`) → Slot(I21)。
fn parse_slot(l: &str, line: usize) -> Result<Slot, ParseError> {
    let Some(open) = l.find('[') else {
        return Err(err(line, "slot must be `name [Filler]`"));
    };
    let name = l[..open].trim();
    let after = l[open + 1..].trim_end();
    let optional = after.ends_with("]?");
    let Some(inner) = after.strip_suffix("]?").or_else(|| after.strip_suffix(']')) else {
        return Err(err(line, "slot filler must be `[Trait]` (optional `?`)"));
    };
    let filler = inner.trim();
    if !ident_ok(name) || (filler != "*" && crate::type_ref::TypeRef::parse(filler).is_err()) {
        return Err(err(
            line,
            "slot name and filler must be identifiers, or use `[*]`",
        ));
    }
    Ok(Slot {
        name: name.to_owned(),
        constraint: if filler == "*" {
            SlotConstraint::AnySign
        } else {
            SlotConstraint::Category(crate::type_ref::TypeRef::parse(filler).unwrap().to_string())
        },
        optional,
    })
}

/// A `syn: slot_features:` entry. The target is a construction slot while a
/// slot-valued RHS remains a deliberately narrow frozen `syn` read.
fn parse_slot_feature_binding(
    line: &str,
    source_line: usize,
) -> Result<SlotFeatureBinding, ParseError> {
    let Some((target, value)) = line.split_once('=') else {
        return Err(err(
            source_line,
            "slot feature entry must be `TARGET.FEATURE = VALUE`",
        ));
    };
    let target = target.trim();
    let mut target_parts = target.split('.');
    let (Some(target_slot), Some(feature), None) = (
        target_parts.next(),
        target_parts.next(),
        target_parts.next(),
    ) else {
        return Err(err(
            source_line,
            "slot feature target must be `TARGET_SLOT.FEATURE`",
        ));
    };
    if !ident_ok(target_slot) || !ident_ok(feature) {
        return Err(err(
            source_line,
            "slot feature target slot and feature must be identifiers",
        ));
    }

    let value = value.trim();
    // 值要嘛是 enum 字面值,要嘛是那個凍結的 syn 讀取——形狀由 reference 模組
    // 定義,這裡只挑訊息。
    if !ident_ok(value) {
        if let Err(error) = reference::parse(&reference::SLOT_SYN_FEATURE, value) {
            return Err(err(
                source_line,
                match error {
                    reference::RefError::SlotNotIdentifier
                    | reference::RefError::PathNotIdentifier => {
                        "slot feature source slot and feature must be identifiers"
                    }
                    _ => "slot feature value must be an enum literal or `$slot.SOURCE.syn.FEATURE`",
                },
            ));
        }
    }

    Ok(SlotFeatureBinding {
        slot: target_slot.to_owned(),
        feature: feature.to_owned(),
        value: value.to_owned(),
        source: SourceLocation::line(source_line),
    })
}

/// 平坦的 construction slot mapping：`map <slot> <operation> [argument]`。
fn parse_slot_map(l: &str, line: usize) -> Result<Option<SlotMapOp>, ParseError> {
    fn take_word(value: &str) -> Option<(&str, &str)> {
        let value = value.trim_start();
        if value.is_empty() {
            return None;
        }
        let end = value.find(char::is_whitespace).unwrap_or(value.len());
        Some((&value[..end], &value[end..]))
    }

    let Some((keyword, rest)) = take_word(l) else {
        return Ok(None);
    };
    if keyword != "map" {
        return Ok(None);
    }
    let Some((slot, rest)) = take_word(rest) else {
        return Err(err(line, "slot mapping must name a slot"));
    };
    let Some((operation, rest)) = take_word(rest) else {
        return Err(err(line, "slot mapping must name an operation"));
    };
    if !ident_ok(slot) {
        return Err(err(line, "slot mapping slot must be a single identifier"));
    }
    // Keep the complete remainder for callable autofill. Sign applications may
    // contain whitespace after commas (`FORM(left: $slot.x, right: y())`).
    let argument = (!rest.trim().is_empty()).then(|| rest.trim());
    let operation = match (operation, argument) {
        ("preserve", None) => SlotMapOp::Preserve {
            slot: slot.to_owned(),
        },
        ("rename", Some(to)) if ident_ok(to) => SlotMapOp::Rename {
            slot: slot.to_owned(),
            to: to.to_owned(),
        },
        ("autofill", Some(filler)) if crate::type_ref::TypeRef::parse(filler).is_ok() => {
            SlotMapOp::AutoFill {
                slot: slot.to_owned(),
                filler: filler.to_owned(),
            }
        }
        ("autofill", Some(filler)) if filler.contains('(') => SlotMapOp::AutoFillCall {
            slot: slot.to_owned(),
            filler: parse_sign_application(filler, line)?,
        },
        ("internalize", None) => SlotMapOp::Internalize {
            slot: slot.to_owned(),
        },
        ("optional", Some("true")) => SlotMapOp::Optional {
            slot: slot.to_owned(),
            optional: true,
        },
        ("optional", Some("false")) => SlotMapOp::Optional {
            slot: slot.to_owned(),
            optional: false,
        },
        _ => {
            return Err(err(
                line,
                "slot mapping must be `map SLOT preserve|internalize`, `map SLOT rename NAME`, `map SLOT autofill NAME|CALL()`, or `map SLOT optional true|false`",
            ));
        }
    };
    Ok(Some(operation))
}

/// 規則行 → Rule(尾綴 `@stage`;body 原文;維度依所在區塊 I25/P44)。
/// Lexurgy 式命名前綴(P46 取徑 A,限 phon):`name: <rule>`。name 可含連字號;
/// 空 body、含空白的 head、保留字(Scan/stage/Then/Else/realization/case/when/
/// propagate)不視為名。回傳 (name, 規則本文)。
fn lexurgy_name_prefix(text: &str) -> Option<(String, &str)> {
    let (head, rest) = text.split_once(':')?;
    let name = head.trim();
    let rest = rest.trim();
    if name.is_empty()
        || rest.is_empty()
        || !name
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-')
        || matches!(
            name,
            "Scan"
                | "stage"
                | "Then"
                | "Else"
                | "then"
                | "else"
                | "realization"
                | "case"
                | "when"
                | "propagate"
                | "Propagate"
        )
    {
        return None;
    }
    Some((name.to_owned(), rest))
}

/// phon block 頭(P46 S2):`<name>:`(冒號後無內容);後接縮排 body 即結構化 block。
/// phon block 頭:`name:` 或 **`name propagate:`**(P46 S4,對映引擎 header
/// modifier)。回傳 (name, rule-level propagate)。
fn phon_block_header(text: &str) -> Option<(String, bool)> {
    let head = text.strip_suffix(':')?.trim();
    // `name propagate` → 整條 rule 迭代到 fixpoint。
    let (name, propagate) = match head
        .strip_suffix("propagate")
        .or_else(|| head.strip_suffix("Propagate"))
    {
        // 尾綴必須是**獨立的字**(前面有空白),否則 `xpropagate` 會被誤判。
        Some(rest) if rest.ends_with(char::is_whitespace) => (rest.trim(), true),
        _ => (head, false),
    };
    if name.is_empty()
        || !name
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-')
        || matches!(
            name,
            "Scan"
                | "stage"
                | "Then"
                | "Else"
                | "then"
                | "else"
                | "realization"
                | "case"
                | "when"
                | "propagate"
                | "Propagate"
        )
    {
        return None;
    }
    Some((name.to_owned(), propagate))
}

/// `Then:`/`Else:` 邊界,可帶 **`propagate`** 修飾(P46 S4,對映引擎 boundary
/// modifier → `PhonBlock::Propagate`)。回傳 (is_then, propagate, inline 語句)。
fn phon_block_boundary(text: &str) -> Option<(bool, bool, Option<String>)> {
    for (kw, is_then) in [
        ("Then", true),
        ("then", true),
        ("Else", false),
        ("else", false),
    ] {
        let Some(rest) = text.strip_prefix(kw) else {
            continue;
        };
        // `Then:` / `Then propagate:` —— propagate 前必須有空白。
        let (rest, propagate) = match rest.strip_prefix(char::is_whitespace) {
            Some(after) => {
                let after = after.trim_start();
                match after
                    .strip_prefix("propagate")
                    .or_else(|| after.strip_prefix("Propagate"))
                {
                    Some(tail) => (tail, true),
                    None => (rest, false),
                }
            }
            None => (rest, false),
        };
        if let Some(after) = rest.trim_start().strip_prefix(':') {
            let inline = after.trim();
            return Some((
                is_then,
                propagate,
                (!inline.is_empty()).then(|| inline.to_owned()),
            ));
        }
    }
    None
}

/// 把 `name:` 下的縮排 body 解析成結構化 `PhonBlock`(對映引擎 `RuleBlock`)。
/// leading 語句 = 第一個 Leaf;`Then:`/`Else:`(inline 或縮排子 block)開後續 block;
/// 同層不得混 Then/Else。
/// 自 block 樹摘出 `stage:` 標記(遞迴,原地移除),回傳 rule 級 stage。
///
/// 容忍度對齊引擎:標記可寫在樹上任一處(手寫 `.qy` 常見寫在 header 下第一行),
/// 但整條 rule 只能有一個值——衝突報錯,與 `lower.rs` 的
/// 「conflicting stage markers in one rule block」同。printer 一律印回**根 block
/// 首行**,故非 canonical 位置的輸入會正規化到不動點(步驟 9 的既有契約)。
fn lift_phon_stage(block: &mut PhonBlock, line: usize) -> Result<Option<Stage>, ParseError> {
    let mut found: Option<Stage> = None;
    let mut visit = |found: &mut Option<Stage>, block: &mut PhonBlock| -> Result<(), ParseError> {
        let PhonBlock::Leaf(statements) = block else {
            return Ok(());
        };
        for statement in statements.iter() {
            let Some(level) = statement.trim().strip_prefix("stage:") else {
                continue;
            };
            let stage = match level.trim() {
                "stem" => Stage::Stem,
                "word" => Stage::Word,
                "phrase" => Stage::Phrase,
                other => return Err(err(line, format!("unknown stage {other:?}"))),
            };
            if found.is_some_and(|previous| previous != stage) {
                return Err(err(line, "conflicting stage markers in one rule block"));
            }
            *found = Some(stage);
        }
        statements.retain(|statement| !statement.trim().starts_with("stage:"));
        Ok(())
    };
    fn walk(
        block: &mut PhonBlock,
        found: &mut Option<Stage>,
        visit: &mut impl FnMut(&mut Option<Stage>, &mut PhonBlock) -> Result<(), ParseError>,
    ) -> Result<(), ParseError> {
        visit(found, block)?;
        match block {
            PhonBlock::Leaf(_) => {}
            PhonBlock::Then(elements) | PhonBlock::Else(elements) => {
                for element in elements {
                    walk(element, found, visit)?;
                }
            }
            PhonBlock::Propagate(inner) => walk(inner, found, visit)?,
        }
        Ok(())
    }
    walk(block, &mut found, &mut visit)?;
    Ok(found)
}

fn parse_phon_block(lines: &[Line]) -> Result<PhonBlock, ParseError> {
    let mut first: Vec<String> = Vec::new();
    let mut subs: Vec<PhonBlock> = Vec::new();
    let mut is_then: Option<bool> = None;
    let mut i = 0usize;
    while i < lines.len() {
        let ln = &lines[i];
        if ln.text.is_empty() {
            i += 1;
            continue;
        }
        let text = ln.text.trim();
        if let Some((then, propagate, inline)) = phon_block_boundary(text) {
            if is_then.is_some_and(|k| k != then) {
                return Err(err(
                    ln.no,
                    "cannot mix `Then:` and `Else:` at one block level",
                ));
            }
            is_then = Some(then);
            let sub = if let Some(stmt) = inline {
                PhonBlock::Leaf(vec![stmt])
            } else {
                let start = i + 1;
                let mut j = start;
                while j < lines.len() && (lines[j].text.is_empty() || lines[j].indent > ln.indent) {
                    j += 1;
                }
                let sub = parse_phon_block(&lines[start..j])?;
                i = j - 1;
                sub
            };
            // P46 S4:`Then propagate:` 只修飾**它引入的那個 element**。
            subs.push(if propagate {
                PhonBlock::Propagate(Box::new(sub))
            } else {
                sub
            });
        } else if is_then.is_some() {
            return Err(err(
                ln.no,
                "statement after a `Then:`/`Else:` boundary must sit inside its block",
            ));
        } else {
            first.push(text.to_owned());
        }
        i += 1;
    }
    Ok(match is_then {
        None => PhonBlock::Leaf(first),
        Some(then) => {
            let mut blocks = vec![PhonBlock::Leaf(first)];
            blocks.extend(subs);
            if then {
                PhonBlock::Then(blocks)
            } else {
                PhonBlock::Else(blocks)
            }
        }
    })
}

/// 拆 `… @name <label>` 後綴(或整行 `@name <label>`):回傳 (剩餘, Option<label>)。
fn split_name_suffix(text: &str) -> (&str, Option<&str>) {
    let text = text.trim();
    if let Some(rest) = text.strip_prefix("@name ") {
        return ("", Some(rest.trim()));
    }
    if let Some((head, name)) = text.rsplit_once(" @name ") {
        return (head.trim(), Some(name.trim()));
    }
    (text, None)
}

/// 標籤須為單一識別字。
fn validate_label(label: Option<&str>, line: usize) -> Result<Option<String>, ParseError> {
    match label {
        Some(name) if ident_ok(name) => Ok(Some(name.to_owned())),
        Some(_) => Err(err(line, "label must be a single identifier")),
        None => Ok(None),
    }
}

fn parse_rule(lang: &mut Language, l: &str, line: usize, dim: Dim) -> Result<Rule, ParseError> {
    // `@stage` is the outermost suffix (parsed first); `@name <label>` is inner.
    let (rest, stage) = match l.rsplit_once(" @stage ") {
        Some((b, s)) => {
            let stage = match s.trim() {
                "stem" => Stage::Stem,
                "word" => Stage::Word,
                "phrase" => Stage::Phrase,
                other => return Err(err(line, format!("unknown stage {other:?}"))),
            };
            (b.trim(), stage)
        }
        None => (l, Stage::Word),
    };
    let (body, name) = match rest.rsplit_once(" @name ") {
        Some((b, label)) => {
            let label = label.trim();
            if !ident_ok(label) {
                return Err(err(line, "rule label must be a single identifier"));
            }
            (b.trim(), Some(label.to_owned()))
        }
        None => (rest, None),
    };
    let mut rule = lang.rule_dim(body, stage, dim);
    rule.name = name;
    rule.source = SourceLocation::line(line);
    Ok(rule)
}

/// 維度區塊上下文。
#[derive(Clone, Copy, PartialEq)]
enum DimKw {
    Syn,
    Phon,
    Sem,
    Prag,
}
impl DimKw {
    fn prefix(self) -> &'static str {
        match self {
            DimKw::Syn => "syn",
            DimKw::Phon => "phon",
            DimKw::Sem => "sem",
            DimKw::Prag => "prag",
        }
    }
    fn to_dim(self) -> Dim {
        match self {
            DimKw::Syn => Dim::Syn,
            DimKw::Phon => Dim::Phon,
            DimKw::Sem => Dim::Sem,
            DimKw::Prag => Dim::Prag,
        }
    }
    fn parse(s: &str) -> Option<DimKw> {
        match s {
            "syn:" => Some(DimKw::Syn),
            "phon:" => Some(DimKw::Phon),
            "sem:" => Some(DimKw::Sem),
            "prag:" => Some(DimKw::Prag),
            _ => None,
        }
    }
}

/// 解析一個容器 body(縮排行序列)→ Vec<Block>(`==` 切 block,統一 body I22)。
fn parse_body(lang: &mut Language, body: &[Line]) -> Result<Vec<Block>, ParseError> {
    let mut blocks = vec![Block::default()];
    if body.is_empty() {
        return Ok(blocks);
    }
    let base = body[0].indent; // level-1 縮排
    let mut cur_dim: Option<DimKw> = None;
    let mut in_slots = false;
    let mut slots_indent = 0usize;
    let mut in_slot_features = false;
    let mut slot_features_indent = 0usize;
    let mut in_feature = false;
    let mut feature_indent = 0usize;
    let mut in_roles = false;
    let mut roles_indent = 0usize;
    // §10.3:sem 的 senses / 衍生邊子區塊。
    let mut in_senses = false;
    let mut senses_indent = 0usize;
    let mut in_edges = false;
    let mut edges_indent = 0usize;
    let mut in_realization = false;
    let mut realization_indent = 0usize;
    // `realization:` 標頭已見、其 `case:` 尚未到。區塊結束時仍是 `Some` = 空 realization。
    let mut pending_realization: Option<usize> = None;
    let mut in_constraints = false;
    let mut constraints_indent = 0usize;

    let mut index = 0usize;
    while index < body.len() {
        let ln = &body[index];
        index += 1;
        let (no, ind, text) = (ln.no, ln.indent, ln.text.as_str());
        if in_slots && ind <= slots_indent {
            in_slots = false;
        }
        if in_slot_features && ind <= slot_features_indent {
            in_slot_features = false;
        }
        if in_feature && ind <= feature_indent {
            in_feature = false;
        }
        if in_roles && ind <= roles_indent {
            in_roles = false;
        }
        if in_senses && ind <= senses_indent {
            in_senses = false;
        }
        if in_edges && ind <= edges_indent {
            in_edges = false;
        }
        if in_realization && ind <= realization_indent {
            if let Some(line) = pending_realization {
                return Err(err(line, EMPTY_REALIZATION));
            }
            in_realization = false;
        }
        if in_constraints && ind <= constraints_indent {
            in_constraints = false;
        }
        if ind == base {
            // level-1:重設維度上下文
            cur_dim = None;
            in_slots = false;
            in_slot_features = false;
            in_feature = false;
            in_roles = false;
            in_senses = false;
            in_edges = false;
            if let Some(line) = pending_realization.take() {
                return Err(err(line, EMPTY_REALIZATION));
            }
            in_realization = false;
            in_constraints = false;
            if text == "pass" {
                blocks.last_mut().unwrap().items.push(SignItem::Pass);
            } else if text == "==" {
                blocks.push(Block::default());
            } else if text == "constraints:" {
                in_constraints = true;
                constraints_indent = ind;
            } else if is_context_head(text) {
                let (case, next) =
                    parse_typed_case(lang, body, index - 1, ExpressionType::SignContext)?;
                blocks
                    .last_mut()
                    .unwrap()
                    .items
                    .push(SignItem::SignExpression(SignExpression {
                        source: case.source,
                        expression: Expression::Case(Box::new(case)),
                    }));
                index = next;
            } else if let Some((name, args)) = belongs_target(text, no)? {
                blocks.last_mut().unwrap().items.push(SignItem::TraitMount {
                    name,
                    kind: crate::TraitMountKind::Declaration,
                    args,
                });
            } else if let Some(dim) = DimKw::parse(text) {
                cur_dim = Some(dim);
            } else if let Some((name, block)) = trait_use(text) {
                // 裸 `X` = 全塊展開;`X[n]` = 第 n 塊。宣告那一份由 `belongs` 產生。
                let kind = match block {
                    Some(index) => crate::TraitMountKind::Block(index),
                    None => crate::TraitMountKind::Whole,
                };
                let (name, args) = split_type_args(&name, no)?;
                blocks
                    .last_mut()
                    .unwrap()
                    .items
                    .push(SignItem::TraitMount { name, kind, args });
            } else if !text.contains("=>")
                && text
                    .split_once('=')
                    .is_some_and(|(f, _)| ident_ok(f.trim()))
            {
                // 頂層非維度 Def(如 `entrenchment = 0.5`)
                let (path, value) = text.split_once('=').unwrap();
                blocks.last_mut().unwrap().items.push(SignItem::Def(Def {
                    path: path.trim().to_owned(),
                    value: value.trim().to_owned(),
                }));
            } else {
                return Err(err(no, format!("unexpected line {text:?} (expected belongs / Name[n] / <dim>: / field = value / ==)")));
            }
            continue;
        }
        // ind > base:維度區塊內容
        if text == "constraints:" && cur_dim == Some(DimKw::Syn) {
            in_constraints = true;
            constraints_indent = ind;
            continue;
        }
        if in_constraints {
            blocks
                .last_mut()
                .unwrap()
                .items
                .push(SignItem::Constraint(parse_constraint(text, no)?));
            continue;
        }
        if text == "parts:" {
            if cur_dim != Some(DimKw::Phon) {
                return Err(err(
                    no,
                    "PHON_PART_WRONG_CONTEXT: parts belongs inside phon",
                ));
            }
            let mut names = std::collections::BTreeSet::new();
            let entry_indent = body.get(index).map(|line| line.indent);
            while index < body.len() && body[index].indent > ind {
                let entry = &body[index];
                if Some(entry.indent) != entry_indent {
                    return Err(err(entry.no, "phon parts must have the same indentation"));
                }
                let (name, template) = match entry.text.split_once('=') {
                    Some((name, value)) => (name.trim(), Some(value.trim())),
                    None => (entry.text.trim(), None),
                };
                if !crate::phon_parts::part_name_valid(name) {
                    return Err(err(
                        entry.no,
                        "PHON_PART_INVALID_SELECTOR: expected a part name",
                    ));
                }
                if !names.insert(name.to_owned()) {
                    return Err(err(entry.no, format!("PHON_PART_DUPLICATE: {name}")));
                }
                if template.is_some_and(|value| {
                    !(value.starts_with('/') && value.ends_with('/') && value.len() >= 2)
                }) {
                    return Err(err(
                        entry.no,
                        "a phon part definition requires a /…/ template",
                    ));
                }
                blocks
                    .last_mut()
                    .unwrap()
                    .items
                    .push(SignItem::PhonPart(crate::PhonPart {
                        id: Some(crate::NodeId::new(
                            crate::IdentityNamespace::Ephemeral,
                            entry.no as u64,
                        )),
                        name: name.to_owned(),
                        template: template.map(str::to_owned),
                        source: SourceLocation::line(entry.no),
                        shadowed: Vec::new(),
                    }));
                index += 1;
            }
            if names.is_empty() {
                return Err(err(no, "parts requires at least one declaration"));
            }
            continue;
        }
        let Some(dim) = cur_dim else {
            if in_constraints {
                blocks
                    .last_mut()
                    .unwrap()
                    .items
                    .push(SignItem::Constraint(parse_constraint(text, no)?));
                continue;
            }
            return Err(err(
                no,
                format!("indented line {text:?} outside a dimension block"),
            ));
        };
        if !in_slots
            && !in_slot_features
            && !in_feature
            && !in_roles
            && !in_senses
            && !in_edges
            && !in_realization
            && is_context_head(text)
        {
            if dim.to_dim() == Dim::Phon {
                return Err(err(
                    no,
                    "phon dimension branching belongs under `realization:`",
                ));
            }
            let (case, next) = parse_typed_case(lang, body, index - 1, dim_context(dim.to_dim()))?;
            blocks
                .last_mut()
                .unwrap()
                .items
                .push(SignItem::SignExpression(SignExpression {
                    source: case.source,
                    expression: Expression::Case(Box::new(case)),
                }));
            index = next;
            continue;
        }
        if in_slots {
            let slot = parse_slot(text, no)?;
            blocks.last_mut().unwrap().items.push(SignItem::Slot(slot));
            continue;
        }
        if in_slot_features {
            let binding = parse_slot_feature_binding(text, no)?;
            blocks
                .last_mut()
                .unwrap()
                .items
                .push(SignItem::SlotFeatureBinding(binding));
            continue;
        }
        if in_feature {
            if let Some(rest) = text.strip_prefix("else ") {
                let Some(SignItem::FeatureRule(rule)) = blocks.last_mut().unwrap().items.last_mut()
                else {
                    return Err(err(no, "`else` without a preceding feature rule"));
                };
                if !rule.then_chain.is_empty() {
                    return Err(err(
                        no,
                        "cannot mix `then` and `else` in one flat rule (use nesting)",
                    ));
                }
                rule.else_chain.push(rest.trim().to_owned());
                rule.branch_sources.push(SourceLocation::line(no));
                continue;
            }
            if let Some(rest) = text.strip_prefix("then ") {
                let Some(SignItem::FeatureRule(rule)) = blocks.last_mut().unwrap().items.last_mut()
                else {
                    return Err(err(no, "`then` without a preceding feature rule"));
                };
                if !rule.else_chain.is_empty() {
                    return Err(err(
                        no,
                        "cannot mix `then` and `else` in one flat rule (use nesting)",
                    ));
                }
                rule.then_chain.push(rest.trim().to_owned());
                rule.branch_sources.push(SourceLocation::line(no));
                continue;
            }
            // Q5′(2026-08-19):`NAME =` + 縮排 `case:` = feature 的**求值寫入**。
            //
            // 先前寫成 `NAME =>`,但 `=>` 在本語言是**累積規則**(沿用音韻的
            // `A => B / C _ D`),而這個項目是**鍵控寫入**(一個 feature 一個,
            // `effective_sign` 按 `(dim, name)` 合併)——名實不符。改用 `=` 之後
            // 兩形態的分工重新成立:`=` 寫入(右端可以是字面值、值域、或一個
            // 算出值的 `case`),`=>` 累積規則。
            //
            // 判別條件是「`=` 右端空白」,故不與 `NAME = VALUE`、`NAME = A | B`、
            // `NAME = enum(...)` 相撞;右端空白而下一行不是 `case:` 仍是明確錯誤。
            // 舊寫法 `NAME =>` + `case:` 若不攔,會掉進下面的規則解析,得到一個
            // 與真正問題無關的訊息(空 body)。這裡直接指出遷移方向。
            if let Some(name) = text.strip_suffix("=>").map(str::trim) {
                let next_is_case = body.get(index).is_some_and(|next| {
                    next.indent > ind
                        && (next.text == "case:"
                            || (next.text.starts_with("case ") && next.text.ends_with(':')))
                });
                if ident_ok(name) && next_is_case {
                    return Err(err(
                        no,
                        "a feature expression is written `NAME =` with an indented `case:`; \
                         `=>` introduces an accumulating rule, not a keyed assignment",
                    ));
                }
            }
            if let Some(name) = text
                .strip_suffix('=')
                .filter(|head| !head.ends_with('='))
                .map(str::trim)
            {
                if !ident_ok(name) {
                    return Err(err(no, "feature expression target must be an identifier"));
                }
                let Some(next_line) = body.get(index) else {
                    return Err(err(no, "feature expression requires a typed case"));
                };
                if next_line.indent <= ind
                    || !(next_line.text == "case:"
                        || (next_line.text.starts_with("case ") && next_line.text.ends_with(':')))
                {
                    return Err(err(
                        no,
                        "feature expression requires an indented typed case",
                    ));
                }
                let expected = ExpressionType::Feature {
                    dim: dim.to_dim(),
                    name: name.to_owned(),
                };
                let (case, next) = parse_typed_case(lang, body, index, expected)?;
                blocks
                    .last_mut()
                    .unwrap()
                    .items
                    .push(SignItem::FeatureExpression(FeatureExpression {
                        dim: dim.to_dim(),
                        name: name.to_owned(),
                        source: SourceLocation::line(no),
                        expression: Expression::Case(Box::new(case)),
                    }));
                index = next;
                continue;
            }
            if text.contains("=>") {
                let rule = parse_rule(lang, text, no, dim.to_dim())?;
                blocks
                    .last_mut()
                    .unwrap()
                    .items
                    .push(SignItem::FeatureRule(rule));
                continue;
            }
            let Some((name, value)) = text.split_once('=') else {
                return Err(err(
                    no,
                    "feature entry must be `NAME = enum(...)`, `NAME = VALUE`, or `NAME => EXPR`",
                ));
            };
            let name = name.trim();
            if !ident_ok(name) {
                return Err(err(no, "feature name must be a single identifier"));
            }
            let value = value.trim();
            // P75:`NAME = enum(...)?` 的尾綴 `?` = 可以沒有值(與 slot/role 同形)。
            let (value, optional) = match value.strip_suffix('?') {
                Some(stripped) => (stripped.trim_end(), true),
                None => (value, false),
            };
            if let Some(domain) = value
                .strip_prefix("enum(")
                .and_then(|v| v.strip_suffix(')'))
            {
                let values = domain
                    .split(',')
                    .map(str::trim)
                    .map(str::to_owned)
                    .collect::<Vec<_>>();
                if values.is_empty() || values.iter().any(|value| !ident_ok(value)) {
                    return Err(err(
                        no,
                        "feature enum must contain one or more identifier values",
                    ));
                }
                let mut unique = std::collections::BTreeSet::new();
                if values.iter().any(|value| !unique.insert(value.clone())) {
                    return Err(err(no, "feature enum values must be unique"));
                }
                blocks
                    .last_mut()
                    .unwrap()
                    .items
                    .push(SignItem::FeatureDecl(FeatureDecl {
                        dim: dim.to_dim(),
                        name: name.to_owned(),
                        values,
                        optional,
                        source: SourceLocation::line(no),
                    }));
            } else {
                // `?` 只對宣告有意義:賦值沒有「可以沒有值」這回事。
                if optional {
                    return Err(err(
                        no,
                        "`?` marks an optional feature *declaration* (`NAME = enum(...)?`), not an assignment",
                    ));
                }
                // 值域:`NAME = VALUE` 是已定案,`NAME = A | B` 是**未定案值域**
                // (候選為這幾個,留給構式收斂)。`|` 在本語言其餘語法與整個
                // stdlib 語料中都未出現,故不與既有寫法相撞。
                let values = value
                    .split('|')
                    .map(str::trim)
                    .map(str::to_owned)
                    .collect::<Vec<_>>();
                if values.iter().any(|value| !ident_ok(value)) {
                    return Err(err(
                        no,
                        "feature value must be an enum identifier, or `A | B` for an undecided value set",
                    ));
                }
                let mut unique = std::collections::BTreeSet::new();
                if values.iter().any(|value| !unique.insert(value.clone())) {
                    return Err(err(no, "feature value alternatives must be unique"));
                }
                blocks
                    .last_mut()
                    .unwrap()
                    .items
                    .push(SignItem::FeatureValue(FeatureValue {
                        dim: dim.to_dim(),
                        name: name.to_owned(),
                        values,
                        source: SourceLocation::line(no),
                    }));
            }
            continue;
        }
        if in_senses {
            // `name = gloss`
            let Some((name, gloss)) = text.split_once('=') else {
                return Err(err(no, "a sense line is `name = gloss`"));
            };
            let (name, gloss) = (name.trim(), gloss.trim());
            if !ident_ok(name) {
                return Err(err(no, "sense name must be an identifier"));
            }
            if gloss.is_empty() {
                return Err(err(no, "sense gloss must not be empty"));
            }
            blocks
                .last_mut()
                .unwrap()
                .items
                .push(SignItem::Sense(crate::Sense {
                    name: name.to_owned(),
                    gloss: gloss.to_owned(),
                    source: SourceLocation::line(no),
                }));
            continue;
        }
        if in_edges {
            // `<to> from <from> <kind> [opaque]`
            let mut parts = text.split_whitespace();
            let (Some(to), Some(keyword), Some(from), Some(kind)) =
                (parts.next(), parts.next(), parts.next(), parts.next())
            else {
                return Err(err(
                    no,
                    "a sense edge is `<sense> from <sense> <kind> [opaque]`",
                ));
            };
            if keyword != "from" {
                return Err(err(no, "a sense edge uses the `from` keyword"));
            }
            let Some(kind) = crate::DerivationKind::parse(kind) else {
                return Err(err(
                    no,
                    "sense edge kind must be metaphor|metonymy|narrow|broaden",
                ));
            };
            let transparency = match parts.next() {
                None => crate::SenseTransparency::Transparent,
                Some(word) => match crate::SenseTransparency::parse(word) {
                    Some(value) => value,
                    None => return Err(err(no, "sense edge modifier must be `opaque`")),
                },
            };
            if parts.next().is_some() {
                return Err(err(no, "trailing text after a sense edge"));
            }
            blocks
                .last_mut()
                .unwrap()
                .items
                .push(SignItem::SenseEdge(crate::SenseEdge {
                    to: to.to_owned(),
                    from: from.to_owned(),
                    kind,
                    transparency,
                    source: SourceLocation::line(no),
                }));
            continue;
        }
        if in_roles {
            if let Some((name, value)) = split_top_level_binding(text, &['=']) {
                let name = name.trim();
                let value = value.trim();
                if value.is_empty() {
                    if !ident_ok(name) {
                        return Err(err(no, "role expression target must be an identifier"));
                    }
                    let Some(next_line) = body.get(index) else {
                        return Err(err(no, "role expression requires a typed case"));
                    };
                    if next_line.indent <= ind
                        || !(next_line.text == "case:"
                            || (next_line.text.starts_with("case ")
                                && next_line.text.ends_with(':')))
                    {
                        return Err(err(no, "role expression requires an indented typed case"));
                    }
                    let (case, next) = parse_typed_case(
                        lang,
                        body,
                        index,
                        ExpressionType::Role {
                            name: name.to_owned(),
                        },
                    )?;
                    blocks
                        .last_mut()
                        .unwrap()
                        .items
                        .push(SignItem::RoleExpression(RoleExpression {
                            name: name.to_owned(),
                            source: SourceLocation::line(no),
                            expression: Expression::Case(Box::new(case)),
                        }));
                    index = next;
                    continue;
                }
                let slot = value
                    .strip_prefix('{')
                    .and_then(|v| v.strip_suffix('}'))
                    .and_then(|inner| reference::parse(&reference::SUBJECT_ONLY, inner).ok())
                    .and_then(|read| read.slot().map(str::to_owned));
                let Some(slot) = slot else {
                    // P75 增修 A:role 的填充者是某個 slot,不會是這個構式自己。
                    // `{$self}` 在此不是形狀錯誤而是回指錯誤,訊息要講對原因。
                    let message = if value.trim() == "{$self}" {
                        "a role cannot be filled by the construction itself; \
                         bind it to a slot (`NAME = {$slot.NAME}`)"
                    } else {
                        "role binding must be `NAME = {$slot.NAME}`"
                    };
                    return Err(err(no, message));
                };
                if !ident_ok(name) {
                    return Err(err(no, "role and slot names must be identifiers"));
                }
                let slot = slot.as_str();
                blocks
                    .last_mut()
                    .unwrap()
                    .items
                    .push(SignItem::RoleBinding(RoleBinding {
                        name: name.to_owned(),
                        slot: slot.trim().to_owned(),
                        source: SourceLocation::line(no),
                    }));
            } else {
                let optional = text.ends_with('?');
                let declaration = text.strip_suffix('?').unwrap_or(text).trim();
                let Some((name, constraint)) = declaration.split_once('[') else {
                    return Err(err(no, "role declaration must be `NAME [Trait]?`"));
                };
                let Some(constraint) = constraint.strip_suffix(']') else {
                    return Err(err(
                        no,
                        "role declaration must close its `[Trait]` constraint",
                    ));
                };
                let constraint = constraint.trim();
                if !ident_ok(name.trim())
                    || (constraint != "*" && crate::type_ref::TypeRef::parse(constraint).is_err())
                {
                    return Err(err(
                        no,
                        "role name and constraint must be identifiers, or use `[*]`",
                    ));
                }
                blocks
                    .last_mut()
                    .unwrap()
                    .items
                    .push(SignItem::RoleDecl(RoleDecl {
                        name: name.trim().to_owned(),
                        constraint: if constraint == "*" {
                            SlotConstraint::AnySign
                        } else {
                            SlotConstraint::Category(constraint.to_owned())
                        },
                        optional,
                        source: SourceLocation::line(no),
                    }));
            }
            continue;
        }
        if in_realization {
            if text == "case:" || (text.starts_with("case ") && text.ends_with(':')) {
                if pending_realization.is_none() {
                    return Err(err(no, "realization may contain one typed case"));
                }
                let (case, next) =
                    parse_typed_case(lang, body, index - 1, ExpressionType::PhonContext)?;
                // 標頭不建節點,`case:` 到了才建——`Realization` 因此在型別上不可能是空的。
                blocks
                    .last_mut()
                    .unwrap()
                    .items
                    .push(SignItem::Realization(Realization { expression: case }));
                pending_realization = None;
                index = next;
                continue;
            }
            return Err(err(
                no,
                "realization must contain a `case:` selecting phon templates by guard",
            ));
        }
        if text == "slots:" {
            if dim != DimKw::Syn {
                return Err(err(no, "`slots:` only under `syn:`"));
            }
            in_slots = true;
            slots_indent = ind;
            continue;
        }
        if text == "slot_features:" {
            if dim != DimKw::Syn {
                return Err(err(no, "`slot_features:` only under `syn:`"));
            }
            in_slot_features = true;
            slot_features_indent = ind;
            continue;
        }
        if text == "feature:" {
            // P71-C:`prag:` 亦支援 `feature:`。P71 R2 要求自造欄位一律先宣告值域,
            // 而 prag 原本沒有這個出口,R2 在該維無處可去。`phon:` 仍不支援——
            // 其 Def 是 UR/模板,規則屬 DSL 音變語言,不走 typed feature 這條。
            if !matches!(dim, DimKw::Syn | DimKw::Sem | DimKw::Prag) {
                return Err(err(
                    no,
                    "`feature:` is only valid under `syn:`, `sem:` or `prag:`",
                ));
            }
            in_feature = true;
            feature_indent = ind;
            continue;
        }
        if text == "roles:" {
            if dim != DimKw::Sem {
                return Err(err(no, "`roles:` is only valid under `sem:`"));
            }
            in_roles = true;
            roles_indent = ind;
            continue;
        }
        if text == "senses:" {
            if dim != DimKw::Sem {
                return Err(err(no, "`senses:` is only valid under `sem:`"));
            }
            in_senses = true;
            senses_indent = ind;
            continue;
        }
        if text == "edges:" {
            if dim != DimKw::Sem {
                return Err(err(no, "`edges:` is only valid under `sem:`"));
            }
            in_edges = true;
            edges_indent = ind;
            continue;
        }
        if text == "realization:" {
            if dim != DimKw::Phon {
                return Err(err(no, "`realization:` is only valid under `phon:`"));
            }
            // **一個 block 至多一個 `realization:`**(2026-08-18)。
            //
            // 沒有這道檢查時,兩個 `realization:` 會 parse 成兩個 `SignItem::Realization`,
            // printer 把它們合併印在**一個** `realization:` 標頭下、兩個 `case:`,
            // 而重新 parse 那份 dump 會撞上「realization may contain one typed case」
            // ——**P21 的 round-trip 恆等就破了**。實測:`ParseError line 10`。
            //
            // 而且求值端一律 `items.iter().find_map(Realization)` **只取第一個**
            // (`system.rs` `realize_phon`、`construction.rs` filler 路徑),
            // 第二個從頭到尾是死的:寫了不生效、存檔後讀不回來。
            if pending_realization.is_some()
                || blocks.last().is_some_and(|block| {
                    block
                        .items
                        .iter()
                        .any(|item| matches!(item, SignItem::Realization(_)))
                })
            {
                return Err(err(
                    no,
                    "a `phon:` block may contain at most one `realization:` — \
                     put every guard in the same `case:`",
                ));
            }
            // 標頭本身不建 item(見下方 `case:` 分支):`Realization` 沒有「空」這個狀態,
            // 型別上就不可能。標頭到 `case:` 之間的空檔由 `pending_realization` 記著,
            // 區塊結束時仍未關掉就報錯。
            pending_realization = Some(no);
            in_realization = true;
            realization_indent = ind;
            continue;
        }
        if let Some(mapping) = parse_slot_map(text, no)? {
            if dim != DimKw::Syn {
                return Err(err(no, "slot mapping is only valid under `syn:`"));
            }
            blocks
                .last_mut()
                .unwrap()
                .items
                .push(SignItem::SlotMap(mapping));
            continue;
        }
        if let Some(rest) = text.strip_prefix("else ") {
            let Some(SignItem::Rule(r) | SignItem::FeatureRule(r)) =
                blocks.last_mut().unwrap().items.last_mut()
            else {
                return Err(err(no, "`else` without a preceding rule"));
            };
            if !r.then_chain.is_empty() {
                return Err(err(
                    no,
                    "cannot mix `then` and `else` in one flat rule (use nesting)",
                ));
            }
            r.else_chain.push(rest.trim().to_owned());
            r.branch_sources.push(SourceLocation::line(no));
            continue;
        }
        if let Some(rest) = text.strip_prefix("then ") {
            let Some(SignItem::Rule(r) | SignItem::FeatureRule(r)) =
                blocks.last_mut().unwrap().items.last_mut()
            else {
                return Err(err(no, "`then` without a preceding rule"));
            };
            if !r.else_chain.is_empty() {
                return Err(err(
                    no,
                    "cannot mix `then` and `else` in one flat rule (use nesting)",
                ));
            }
            r.then_chain.push(rest.trim().to_owned());
            r.branch_sources.push(SourceLocation::line(no));
            continue;
        }
        // phon 維:`/…/` = UR/模板 Def;其餘 = phon 規則
        if dim == DimKw::Phon && text.starts_with('/') && text.ends_with('/') && text.len() >= 2 {
            blocks.last_mut().unwrap().items.push(SignItem::Def(Def {
                path: "phon".to_owned(),
                value: text.to_owned(),
            }));
            continue;
        }
        // `path = value`(Path + `=`,非 `=>`)→ Def(path 加維度前綴);
        // 否則視為該維規則(phon 的 dsl 動詞、`A => B`、syn/sem/prag 規則於 12d)。
        let definition = if text.contains("=>") {
            None
        } else {
            text.split_once('=')
        };
        if let Some((field, _)) = definition {
            if dim == DimKw::Phon {
                // phon has no consumable `field = value` metadata: only a `/…/`
                // UR template, a rule, or `realization:`.
                return Err(err(
                    no,
                    "`phon:` takes a `/…/` UR template, a rule, or `realization:` — not a `field = value` definition",
                ));
            }
            let field = field.trim();
            let path = format!("{}.{}", dim.prefix(), field);
            parse_path(&path)
                .map_err(|error| err(no, format!("invalid definition path {field:?}: {error}")))?;
            let (field, value) = text.split_once('=').unwrap();
            blocks.last_mut().unwrap().items.push(SignItem::Def(Def {
                path: format!("{}.{}", dim.prefix(), field.trim()),
                value: value.trim().to_owned(),
            }));
        } else if dim == DimKw::Phon
            && phon_block_header(text).is_some()
            && index < body.len()
            && body[index].indent > ind
        {
            // phon: bare `name:` header + indented body = structured Lexurgy block
            // (P46 S2).
            let (name, propagate) = phon_block_header(text).expect("checked above");
            let start = index;
            while index < body.len() && (body[index].text.is_empty() || body[index].indent > ind) {
                index += 1;
            }
            let mut block = parse_phon_block(&body[start..index])?;
            // P46/P3:`stage:` 在引擎裡是 **rule 級**屬性,不是語句
            // (`tshiatun/crates/dsl/src/lower.rs`:掃全 block 樹取一個值、
            // 衝突報錯、lower 時自 leaf 丟棄)。故在此提升進 `Rule.stage`,
            // 不留在 Leaf 裡——否則同一個 stratum 標記會有兩個權威存放處
            // (Leaf 字串 vs `Rule.stage`),而只有前者到得了引擎、只有後者
            // 到得了 ④Ordered 與步驟 12 的 stage 切片。
            let stage = lift_phon_stage(&mut block, no)?.unwrap_or(Stage::Word);
            let mut r = lang.rule_dim(String::new(), stage, Dim::Phon);
            r.name = Some(name);
            r.propagate = propagate;
            r.phon_block = Some(block);
            r.source = SourceLocation::line(no);
            blocks.last_mut().unwrap().items.push(SignItem::Rule(r));
        } else {
            // phon: accept a Lexurgy-style `name:` prefix (P46 取徑 A, inline).
            let (prefix_name, rule_text) = match (dim, lexurgy_name_prefix(text)) {
                (DimKw::Phon, Some((name, rest))) => (Some(name), rest),
                _ => (None, text),
            };
            let mut r = parse_rule(lang, rule_text, no, dim.to_dim())?;
            r.name = prefix_name.or(r.name);
            blocks.last_mut().unwrap().items.push(SignItem::Rule(r));
        }
    }
    if let Some(line) = pending_realization {
        return Err(err(line, EMPTY_REALIZATION));
    }
    Ok(blocks)
}

/// 空 `realization:` 的診斷。`REALIZATION_EMPTY`(check 期,Error)仍在,但那道太晚:
/// 型別上要讓 `Realization` 沒有「空」這個狀態,parser 就不能產出它。
const EMPTY_REALIZATION: &str =
    "`realization:` must contain a `case:` selecting phon templates by guard";

/// 剝除 `/* … */` 區塊註解(可跨行、行內、整行;非巢狀,首個 `*/` 結束;未閉合視為
/// 至檔尾)。**保留換行**以維持行號一致(錯誤定位不漂移);註解內容以空白取代,
/// 使整行註解成空白行(被 parser 略過)、行尾/行內註解不影響縮排與 token。
/// 註解於 canonical 不保留(IR dump 慣例)。
///
/// **公開供 `.chg` 重用**:三種格式(`.qy`/`.lang`/`.chg`)共用同一套區塊註解
/// (擁有者 2026-07-12 定案;`#` 在 `.qy` 已被詞界 D19 佔用,故不可當註解)。
pub fn strip_comments(src: &str) -> String {
    let mut out = String::with_capacity(src.len());
    let mut chars = src.chars().peekable();
    let mut in_comment = false;
    while let Some(c) = chars.next() {
        if in_comment {
            if c == '*' && chars.peek() == Some(&'/') {
                chars.next();
                in_comment = false;
            } else if c == '\n' {
                out.push('\n'); // 保留行號
            }
        } else if c == '/' && chars.peek() == Some(&'*') {
            chars.next();
            in_comment = true;
        } else {
            out.push(c);
        }
    }
    out
}

pub fn parse(src: &str) -> Result<Language, ParseError> {
    conlang_observability::trace_entry!("language::parser", "parse");
    let mut lang = Language::new();
    let src = strip_comments(src);
    let lines: Vec<Line> = src
        .lines()
        .enumerate()
        .map(|(i, raw)| Line {
            no: i + 1,
            indent: indent_of(raw),
            text: raw.trim().to_owned(),
        })
        .collect();

    parse_lines(&mut lang, &lines, false)?;
    Ok(lang)
}

fn parse_lines(lang: &mut Language, lines: &[Line], nested: bool) -> Result<(), ParseError> {
    let mut i = 0usize;
    let mut seen_language = nested;
    while i < lines.len() {
        let ln = &lines[i];
        if ln.text.is_empty() {
            i += 1;
            continue;
        }
        // 舊 v2 schema 標頭:**顯式拒絕**,不是靜默忽略,也不是放它掉進 dsl 域。
        //
        // v1 於 2026-07-24 硬移除後,這行對解析、canonical dump 與 identity digest
        // 皆零影響——留著「認得但無意義」的語法會讓作者以為它有作用。
        //
        // 但也不能只把分支刪掉:`.lang` 把首個 language 構造前的內容 verbatim 交給
        // dsl 域(裁決1),所以那行會被送進 tshiatun 的 lexer,得到
        // `parse error at line 1: … expected: {Arrow, Lt, RepeatPlus, …}`
        // ——拿著舊檔的人完全看不出問題在哪。同 I17-d:顯式拒絕優於難懂的下游錯誤。
        if ln.text == "schema conlang.lang/v2" {
            return Err(err(
                ln.no,
                "`schema conlang.lang/v2` is retired; delete this line \
                 (it never affected parsing, canonical dump, or identity digest)",
            ));
        }
        if ln.text.starts_with("prosody =") {
            return Err(err(
                ln.no,
                "`prosody = …` is retired; use DSL `Prosody LEVEL < …` in the declaration preamble",
            ));
        }
        if (ln.text == "export" || ln.text.starts_with("export "))
            && container_head(&ln.text).is_none()
        {
            return Err(err(
                ln.no,
                "`export` must prefix a trait, sign or paradigm declaration",
            ));
        }
        // dsl 域 verbatim(首個 language 頭之前)
        if !seen_language && !is_language_head(&ln.text) {
            lang.dsl_decls.push(ln.text.clone());
            i += 1;
            continue;
        }
        seen_language = true;

        if ln.text == "distribution:" {
            let base = ln.indent;
            i += 1;
            while i < lines.len() && (lines[i].text.is_empty() || lines[i].indent > base) {
                let l2 = &lines[i];
                i += 1;
                if l2.text.is_empty() {
                    continue;
                }
                let Some((k, v)) = l2.text.split_once('=') else {
                    return Err(err(l2.no, "distribution entry must be `key = value`"));
                };
                lang.distribution
                    .push((k.trim().to_owned(), v.trim().to_owned()));
            }
        } else if let Some((kw, name_raw)) = container_head(&ln.text) {
            let exported = ln.text.starts_with("export ");
            let header_indent = ln.indent;
            let header_line = ln.no;
            i += 1;
            // 蒐集 body(縮排 > header 的非空行)
            let mut body: Vec<Line> = Vec::new();
            while i < lines.len() {
                if lines[i].text.is_empty() {
                    i += 1;
                    continue;
                }
                if lines[i].indent <= header_indent {
                    break;
                }
                body.push(Line {
                    no: lines[i].no,
                    indent: lines[i].indent,
                    text: lines[i].text.clone(),
                });
                i += 1;
            }
            match kw {
                "paradigm" => {
                    if name_raw.contains('<') {
                        return Err(err(header_line, "paradigms cannot have type parameters"));
                    }
                    let Some(first) = body.first() else {
                        return Err(err(
                            header_line,
                            "paradigm requires one bundle-matching `case`",
                        ));
                    };
                    if !first.text.starts_with("case") {
                        return Err(err(
                            first.no,
                            "paradigm body must be one first-match `case [feature, ...]:`",
                        ));
                    }
                    let (selector, next) =
                        parse_typed_case(lang, &body, 0, ExpressionType::SignContext)?;
                    if next != body.len() {
                        return Err(err(
                            body[next].no,
                            "paradigm may contain only its selector case",
                        ));
                    }
                    if selector.selection != CaseSelection::FirstMatch
                        || selector.match_features.is_empty()
                        || selector.scrutinee.is_some()
                    {
                        return Err(err(
                            selector.source.line,
                            "paradigm selector must be `case [feature, ...]:`",
                        ));
                    }
                    let Some(base) = selector.branches.last() else {
                        return Err(err(header_line, "paradigm selector requires branches"));
                    };
                    if !matches!(base.condition, CaseCondition::Base) {
                        return Err(err(
                            header_line,
                            "paradigm requires a final non-empty `base:` branch",
                        ));
                    }
                    for branch in &selector.branches {
                        if !branch.belongs.is_empty()
                            || !matches!(&branch.result, Expression::SignApplication(application) if application.callee.named().is_some())
                        {
                            return Err(err(
                                branch.source.line,
                                "paradigm branches must return an explicit Sign application such as `be()`",
                            ));
                        }
                    }
                    lang.add_paradigm(name_raw.to_owned(), selector);
                    if let Some(value) = lang.paradigms.last_mut() {
                        value.exported = exported;
                    }
                }
                "sign" => {
                    if name_raw.contains('<') {
                        return Err(err(header_line, "signs cannot have type parameters"));
                    }
                    let (body, members) = parse_scoped_body(lang, &body)?;
                    let blocks = parse_body(lang, &body)?;
                    let items: Vec<SignItem> = blocks.into_iter().flat_map(|b| b.items).collect();
                    lang.add_sign(name_raw.to_owned(), items);
                    if let Some(value) = lang.signs.last_mut() {
                        value.body.members = members;
                        value.exported = exported;
                    }
                }
                _ => {
                    if nested && kw == "global trait" {
                        return Err(err(header_line, "global traits cannot be nested"));
                    }
                    let (body, members) = parse_scoped_body(lang, &body)?;
                    let blocks = parse_body(lang, &body)?;
                    let (base_name, type_params) = split_type_params(name_raw, header_line)?;
                    lang.add_trait(TraitDef {
                        exported,
                        name: base_name.to_owned(),
                        global: kw == "global trait",
                        marker: kw == "marker trait",
                        type_params,
                        body: (blocks, members).into(),
                    });
                }
            }
        } else {
            return Err(err(ln.no, format!("unexpected line {:?}", ln.text)));
        }
    }
    Ok(())
}

/// Shared declaration-body parser. Member declarations never consume block indices.
fn parse_scoped_body(
    lang: &mut Language,
    body: &[Line],
) -> Result<(Vec<Line>, Language), ParseError> {
    let (body, member_lines) = extract_members(body);
    let mut members = Language::new();
    members.next_rule = lang.next_rule;
    members.next_sign = lang.next_sign;
    members.next_paradigm = lang.next_paradigm;
    parse_lines(&mut members, &member_lines, true)?;
    lang.next_rule = members.next_rule;
    lang.next_sign = members.next_sign;
    lang.next_paradigm = members.next_paradigm;
    Ok((body, members))
}

fn extract_members(body: &[Line]) -> (Vec<Line>, Vec<Line>) {
    let Some(first) = body.first() else {
        return (vec![], vec![]);
    };
    let mut content = Vec::new();
    let mut members = Vec::new();
    let mut in_member = false;
    for line in body {
        if line.indent == first.indent {
            in_member = container_head(&line.text).is_some();
        }
        if in_member {
            members.push(line.clone());
        } else {
            content.push(line.clone());
        }
    }
    (content, members)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dsl_region_is_verbatim_by_file_position() {
        let l = parse("Feature voice(+voice, -voice)\n\ndistribution:\n    /k/ = 0.15\n").unwrap();
        assert_eq!(l.dsl_decls, vec!["Feature voice(+voice, -voice)"]);
        assert_eq!(l.distribution, vec![("/k/".to_owned(), "0.15".to_owned())]);
    }

    #[test]
    fn rejects_retired_language_prosody_syntax() {
        let error = parse("prosody = μ σ\n").unwrap_err();
        assert!(error.msg.contains("retired"), "{error}");
    }

    #[test]
    fn errors_are_located() {
        let e = parse("sign s:\n    ??bad\n").unwrap_err();
        assert_eq!(e.line, 2);
    }

    #[test]
    fn parses_syn_slot_feature_bindings_with_source_locations() {
        let language = parse(
            r#"sign Clause:
    syn:
        slots:
            target [Nominal]
            source [Nominal]
        slot_features:
            target.case = nominative
            target.number = $slot.source.syn.number
"#,
        )
        .expect("parse slot feature bindings");
        let clause = language.sign_named("Clause").expect("Clause sign");
        let bindings = clause
            .items
            .iter()
            .filter_map(|item| match item {
                SignItem::SlotFeatureBinding(binding) => Some(binding),
                _ => None,
            })
            .collect::<Vec<_>>();

        assert_eq!(bindings.len(), 2);
        assert_eq!(bindings[0].slot, "target");
        assert_eq!(bindings[0].feature, "case");
        assert_eq!(bindings[0].value, "nominative");
        assert_eq!(bindings[0].source.line, 7);
        assert_eq!(bindings[1].slot, "target");
        assert_eq!(bindings[1].feature, "number");
        assert_eq!(bindings[1].value, "$slot.source.syn.number");
        assert_eq!(bindings[1].source.line, 8);
    }

    #[test]
    fn rejects_malformed_or_non_syn_slot_feature_bindings() {
        let outside_syn = parse(
            r#"sign Bad:
    sem:
        slot_features:
            target.case = nominative
"#,
        )
        .unwrap_err();
        assert_eq!(outside_syn.line, 3);
        assert!(outside_syn.msg.contains("only under `syn:`"));

        let invalid_read = parse(
            r#"sign Bad:
    syn:
        slot_features:
            target.case = $slot.source.sem.number
"#,
        )
        .unwrap_err();
        assert_eq!(invalid_read.line, 4);
        assert!(invalid_read.msg.contains("enum literal"));

        let invalid_target = parse(
            r#"sign Bad:
    syn:
        slot_features:
            target.case.extra = nominative
"#,
        )
        .unwrap_err();
        assert_eq!(invalid_target.line, 4);
        assert!(invalid_target.msg.contains("TARGET_SLOT.FEATURE"));
    }
}
