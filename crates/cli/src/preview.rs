//! Debug this module with `CONLANG_LOG=cli::preview=debug`; logs go to the host subscriber.
use crate::CliError;
use conlang_app::preview::{
    compile_preview_language, preview_system, PreviewRequest, PreviewResult,
};
use conlang_language::{DerivationContext, Dim, Severity};
use std::collections::BTreeSet;
use std::fmt::Write;

pub(super) fn run(args: &[String], out: &mut String) -> Result<(), CliError> {
    conlang_observability::trace_entry!("cli::preview", "run");
    // Recursive Sign evaluation needs more than the Windows executable's default
    // stack in debug builds. Set the budget at the host boundary, not in the engine
    // or tests; the same command works in both debug and release builds.
    // A new OS thread does not inherit tracing context. Carry the subscriber
    // and current request span; this also supports scoped subscribers in tests.
    let parent_span = tracing::Span::current();
    let dispatcher = tracing::dispatcher::get_default(Clone::clone);
    std::thread::scope(|scope| {
        std::thread::Builder::new()
            .name("lang-preview".into())
            .stack_size(16 * 1024 * 1024)
            .spawn_scoped(scope, || {
                tracing::dispatcher::with_default(&dispatcher, || {
                    parent_span.in_scope(|| run_inner(args, out))
                })
            })
            .map_err(|e| CliError::Preview(format!("無法啟動推導: {e}")))?
            .join()
            .map_err(|_| CliError::Preview("推導工作執行緒異常終止".into()))?
    })
}

fn run_inner(args: &[String], out: &mut String) -> Result<(), CliError> {
    let file = args
        .first()
        .filter(|s| !s.starts_with('-'))
        .ok_or_else(|| CliError::Usage("preview 需要 .lang 路徑與 --sign NAME".into()))?;
    let mut request = PreviewRequest {
        sign: String::new(),
        slots: Vec::new(),
        context: DerivationContext::new(),
    };
    let mut application = None;
    let mut inventory = false;
    let mut project = None;
    let mut inspect = false;
    let mut paradigm = false;
    let mut compare = None;
    let mut trace = false;
    let mut seen = BTreeSet::new();
    let mut index = 1;
    while index < args.len() {
        let flag = args[index].as_str();
        if flag == "--inventory" {
            if inventory {
                return Err(CliError::Usage("重複 --inventory".into()));
            }
            inventory = true;
            index += 1;
            continue;
        }
        if flag == "--inspect" {
            if inspect {
                return Err(CliError::Usage("重複 --inspect".into()));
            }
            inspect = true;
            index += 1;
            continue;
        }
        if flag == "--trace" {
            if trace {
                return Err(CliError::Usage("重複 --trace".into()));
            }
            trace = true;
            index += 1;
            continue;
        }
        if ![
            "--sign",
            "--paradigm",
            "--slot",
            "--context",
            "--compare",
            "--project",
            "--application",
        ]
        .contains(&flag)
        {
            return Err(CliError::Usage(format!("preview 不支援 {flag}")));
        }
        let value = args
            .get(index + 1)
            .filter(|s| !s.starts_with("--") && !s.is_empty())
            .ok_or_else(|| CliError::Usage(format!("{flag} 缺少值")))?;
        let key = match flag {
            "--slot" | "--context" => assignment(value)?.0.to_owned(),
            _ => String::new(),
        };
        if !seen.insert((flag, key)) {
            return Err(CliError::Usage(format!("重複設定 {flag} {value}")));
        }
        match flag {
            "--sign" | "--paradigm" => {
                if !request.sign.is_empty() {
                    return Err(CliError::Usage("--sign 與 --paradigm 只能選一個".into()));
                }
                request.sign = value.clone();
                paradigm = flag == "--paradigm";
            }
            "--project" => project = Some(value.as_str()),
            "--application" => application = Some(value.as_str()),
            "--compare" => compare = Some(value),
            "--slot" => {
                let (slot, sign) = assignment(value)?;
                request.slots.push((slot.into(), sign.into()));
            }
            "--context" => {
                let (path, value) = assignment(value)?;
                let (dim, name) = path
                    .split_once('.')
                    .filter(|(_, name)| !name.is_empty())
                    .ok_or_else(|| {
                        CliError::Usage("context 格式為 syn.number=plural（或 sem / prag）".into())
                    })?;
                let dim = match dim {
                    "syn" => Dim::Syn,
                    "sem" => Dim::Sem,
                    "prag" => Dim::Prag,
                    _ => return Err(CliError::Usage(format!("context 不支援維度 {dim}"))),
                };
                request.context = request.context.feature(dim, name, value);
            }
            _ => unreachable!(),
        }
        index += 2;
    }
    if inventory {
        if !request.sign.is_empty()
            || inspect
            || application.is_some()
            || compare.is_some()
            || trace
            || !request.slots.is_empty()
            || !request.context.features().is_empty()
        {
            return Err(CliError::Usage("--inventory 只搭配來源與 --project".into()));
        }
        let system = load_system(file, project)?;
        let program = &system.artifacts.grammar.program;
        writeln!(out, "音段數: {}", program.env.inv.len()).ok();
        let classes: std::collections::BTreeMap<_, _> = program.classes.iter().collect();
        for (name, members) in classes {
            let names: Vec<_> = members
                .iter()
                .filter_map(|id| program.env.syms.resolve(*id))
                .collect();
            writeln!(out, "Class {name}: {}", names.join(", ")).ok();
        }
        return Ok(());
    }
    if request.sign.is_empty() {
        return Err(CliError::Usage(
            "preview 需要 --sign NAME 指定要觀察的 Sign／構式".into(),
        ));
    }
    if application.is_some() && (!inspect || paradigm) {
        return Err(CliError::Usage(
            "--application 需搭配 --sign 呼叫環境與 --inspect".into(),
        ));
    }
    if inspect || paradigm {
        if compare.is_some() {
            return Err(CliError::Usage("選擇／參數檢視不支援 --compare".into()));
        }
        return inspect_value(file, project, &request, paradigm, application, trace, out);
    }
    let current = load(file, project, &request)?;
    // Evaluate both before writing a success report: a failed baseline is not an empty language.
    let previous = compare
        .map(|file| load(file, project, &request))
        .transpose()?;
    writeln!(out, "來源: {file}\n目標: {}", request.sign).ok();
    for (slot, sign) in &request.slots {
        writeln!(out, "填槽: {slot} = {sign}").ok();
    }
    for ((dim, name), value) in request.context.features() {
        writeln!(out, "Context: {dim:?}.{name} = {value}").ok();
    }
    writeln!(
        out,
        "\n表層: {:?}\n音形實現輸入: {:?}",
        current.derivation.surface,
        current.derivation.realization.input.as_str()
    )
    .ok();
    out.push_str("\n特徵與語義:\n");
    for (path, value) in &current.observations {
        if path != "surface" && !value.is_empty() {
            writeln!(out, "  {path} = {value:?}").ok();
        }
    }
    if let Some(previous) = &previous {
        writeln!(
            out,
            "\n與 {} 比較（相同填槽與 context）:",
            compare.map(String::as_str).unwrap_or_default()
        )
        .ok();
        let keys: BTreeSet<_> = previous
            .observations
            .keys()
            .chain(current.observations.keys())
            .collect();
        let mut changes = 0;
        for key in keys {
            let before = previous.observations.get(key);
            let after = current.observations.get(key);
            if before != after {
                changes += 1;
                let show = |v: Option<&String>| {
                    v.map(|s| format!("{s:?}"))
                        .unwrap_or_else(|| "（不存在）".into())
                };
                writeln!(out, "  {key}: {} → {}", show(before), show(after)).ok();
            }
        }
        if changes == 0 {
            out.push_str("  本次推導的音形、特徵與語義相同；不代表整份語言沒有改變。\n");
        } else if previous.derivation.surface == current.derivation.surface {
            out.push_str("  表層相同，但內部特徵或語義已改變。\n");
        }
    }
    diagnostics("目前來源", &current, trace, out);
    if let Some(previous) = &previous {
        diagnostics("比較來源", previous, trace, out);
    }
    if trace {
        render_trace("目前來源", &current, out);
        if let Some(previous) = &previous {
            render_trace("比較來源", previous, out);
        }
    }
    let has_errors = |result: &PreviewResult| {
        result
            .compilation_diagnostics
            .iter()
            .any(|d| d.severity == Severity::Error)
            || result.derivation.has_errors()
    };
    if has_errors(&current) || previous.as_ref().is_some_and(has_errors) {
        return Err(CliError::Preview(
            "推導含錯誤診斷，以上結果不可視為成功".into(),
        ));
    }
    Ok(())
}

fn assignment(value: &str) -> Result<(&str, &str), CliError> {
    value
        .split_once('=')
        .filter(|(a, b)| !a.trim().is_empty() && !b.trim().is_empty())
        .ok_or_else(|| CliError::Usage(format!("預期 NAME=VALUE，得到 {value:?}")))
}

fn load_system(
    file: &str,
    project: Option<&str>,
) -> Result<conlang_language::CompiledSystem, CliError> {
    let source =
        std::fs::read_to_string(file).map_err(|e| CliError::Preview(format!("{file}: {e}")))?;
    let language = conlang_language::Language::parse(&source)
        .map_err(|e| CliError::Preview(format!("{file}: 解析失敗: {e}")))?;
    let packages = project
        .map(conlang_persistence::GraphStore::resolve_authoring_packages)
        .transpose()
        .map_err(|e| CliError::Preview(e.to_string()))?;
    compile_preview_language(language, packages.as_ref())
        .map_err(|e| CliError::Preview(format!("{file}: {e}")))
}

fn load(
    file: &str,
    project: Option<&str>,
    request: &PreviewRequest,
) -> Result<PreviewResult, CliError> {
    preview_system(&load_system(file, project)?, request)
        .map_err(|e| CliError::Preview(format!("{file}: {e}")))
}

fn inspect_value(
    file: &str,
    project: Option<&str>,
    request: &PreviewRequest,
    paradigm: bool,
    application: Option<&str>,
    trace: bool,
    out: &mut String,
) -> Result<(), CliError> {
    let system = load_system(file, project)?;
    let evaluated = if paradigm {
        system.evaluate_paradigm(&request.sign, &request.context)
    } else {
        system.evaluate_sign_expression(&request.sign, &request.context)
    }
    .map_err(|e| CliError::Preview(e.to_string()))?;
    let evaluated = if let Some(source) = application {
        let application = conlang_language::parser::parse_sign_application_source(source)
            .map_err(|e| CliError::Preview(e.to_string()))?;
        system
            .evaluate_application(&evaluated.value, &application)
            .map_err(|e| CliError::Preview(e.to_string()))?
    } else {
        evaluated
    };
    let mut value = evaluated.value;
    if !request.slots.is_empty() {
        let fillers: Vec<_> = request
            .slots
            .iter()
            .map(|(slot, sign)| conlang_language::construction::SlotFiller::sign(slot, sign))
            .collect();
        value = system
            .apply_arguments(&value, &fillers)
            .map_err(|e| CliError::Preview(e.to_string()))?;
    }
    let name = match &value {
        conlang_language::SignValue::Stored(v) => &v.sign.name,
        conlang_language::SignValue::Applied(v) => &v.construction,
    };
    writeln!(
        out,
        "來源: {file}\n選擇／參數檢視（未執行最終音形推導）\n成員: {name}\n身分: {:?}\n飽和: {}",
        value.sign_id(),
        value.is_saturated()
    )
    .ok();
    for parameter in value.residual_parameters() {
        writeln!(
            out,
            "剩餘參數: {} {:?} optional={}",
            parameter.name, parameter.constraint, parameter.optional
        )
        .ok();
    }
    if let Some(token) = value.token() {
        for filler in &token.fillers {
            writeln!(out, "填入: {} = {}", filler.slot, filler.name).ok();
        }
    }
    if trace {
        for record in evaluated.cases {
            writeln!(
                out,
                "分支: {:?} 行 {} {:?}",
                record.status, record.source.line, record.paradigm
            )
            .ok();
            if let Some(code) = record.diagnostic_code {
                writeln!(out, "診斷: {code}").ok();
            }
        }
    }
    Ok(())
}

fn diagnostics(label: &str, result: &PreviewResult, trace: bool, out: &mut String) {
    let mut summaries = std::collections::BTreeMap::new();
    for diagnostic in result
        .compilation_diagnostics
        .iter()
        .chain(&result.derivation.diagnostics)
    {
        if !trace && diagnostic.severity != Severity::Error {
            *summaries.entry(diagnostic.code).or_insert(0usize) += 1;
            continue;
        }
        writeln!(
            out,
            "{label} [{:?} {}] {}",
            diagnostic.severity, diagnostic.code, diagnostic.message
        )
        .ok();
    }
    for case in &result.derivation.cases {
        if let Some(code) = case.diagnostic_code {
            writeln!(out, "{label} [分支診斷 {code}] 來源行 {}", case.source.line).ok();
        }
    }
    for step in &result.derivation.phon_steps {
        for diagnostic in &step.diags {
            writeln!(
                out,
                "{label} [音韻 {:?}] {}: {}",
                diagnostic.level, step.rule, diagnostic.message
            )
            .ok();
        }
    }
    if !summaries.is_empty() {
        writeln!(
            out,
            "\n{label}有 {} 則非錯誤診斷（加 --trace 查看內容）:",
            summaries.values().sum::<usize>()
        )
        .ok();
        for (code, count) in summaries {
            writeln!(out, "  {code}: {count}").ok();
        }
    }
}

fn render_trace(label: &str, result: &PreviewResult, out: &mut String) {
    use conlang_language::synchronic::RuleStatus;
    use conlang_language::system::CaseBranchStatus;
    let result = &result.derivation;
    writeln!(
        out,
        "\n{label}引擎紀錄（依類型分組，行號為各來源內的位置）:"
    )
    .ok();
    for entry in &result.rules {
        let rule = &entry.record;
        let status = match rule.status {
            RuleStatus::Matched => "符合",
            RuleStatus::Unmatched => "未符合",
            RuleStatus::Error => "錯誤",
        };
        writeln!(
            out,
            "  規則 {} / {}: {status}，值{}改變；來源 {}行 {}",
            entry.unit,
            rule.rule_id,
            if rule.changed { "已" } else { "未" },
            rule.source_package
                .as_deref()
                .map(|p| format!("{p} "))
                .unwrap_or_default(),
            rule.source.line
        )
        .ok();
        for read in &rule.slot_reads {
            writeln!(
                out,
                "    讀取 {}.{:?}.{} = {}",
                read.slot,
                read.dim,
                read.path,
                read.value.as_deref().unwrap_or("（缺值）")
            )
            .ok();
        }
        for read in &rule.self_reads {
            writeln!(
                out,
                "    讀取 self.{:?}.{} = {}",
                read.dim,
                read.path,
                read.value.as_deref().unwrap_or("（缺值）")
            )
            .ok();
        }
        if let Some(message) = &rule.diag {
            writeln!(out, "    {message}").ok();
        }
    }
    for case in &result.cases {
        let status = match case.status {
            CaseBranchStatus::Matched => "符合",
            CaseBranchStatus::Unmatched => "未符合",
            CaseBranchStatus::MoreSpecificBlocked => "被較具體分支阻擋",
        };
        writeln!(
            out,
            "  分支 {}: {status}；來源行 {}",
            case.branch + 1,
            case.source.line
        )
        .ok();
        if let Some(p) = &case.paradigm {
            writeln!(out, "    Paradigm {} / 成員 {}", p.paradigm, p.member).ok();
        }
        if let Some(code) = case.diagnostic_code {
            writeln!(out, "    {code}").ok();
        }
    }
    for occurrence in &result.occurrences {
        if let Some(form) = &occurrence.realization {
            writeln!(out, "  填槽 {} 的音形實現: {form:?}", occurrence.slot_path).ok();
        }
        for (dim, name, value) in &occurrence.constraints {
            writeln!(out, "    約束 {dim:?}.{name} = {value}").ok();
        }
    }
    if let Some(material) = result.token.phon_material() {
        for emission in &material.emissions {
            if emission.part.is_none() {
                continue;
            }
            writeln!(
                out,
                "  形式部分 {}: [{}..{})；來源 {}；節點 {}；來源行 {}；路徑 {}",
                emission.reference,
                emission.start,
                emission.end,
                emission.source_sign,
                emission
                    .definition_id
                    .as_ref()
                    .map(ToString::to_string)
                    .unwrap_or_else(|| "未綁定".into()),
                emission.definition.line,
                if emission.occurrence_path.is_empty() {
                    "$self".into()
                } else {
                    emission.occurrence_path.join(".")
                }
            )
            .ok();
            for origin in &emission.shadowed_definitions {
                writeln!(
                    out,
                    "    覆寫來源: 節點 {}；來源行 {}",
                    origin
                        .id
                        .as_ref()
                        .map(ToString::to_string)
                        .unwrap_or_else(|| "未綁定".into()),
                    origin.source.line
                )
                .ok();
            }
        }
    }
    for (index, step) in result.phon_steps.iter().enumerate() {
        writeln!(out, "  音韻步驟 {}: {}", index + 1, step.rule).ok();
    }
    writeln!(
        out,
        "  音形實現 {:?} → 表層 {:?}",
        result.realization.input.as_str(),
        result.surface
    )
    .ok();
}
