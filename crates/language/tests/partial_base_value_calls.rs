use conlang_language::construction::SlotFiller;
use conlang_language::parser::parse_sign_application_source;
use conlang_language::system::{DerivationContext, SignExpressionEvaluation, SignValue};
use conlang_language::{compile_system, CaseBranchStatus, CompiledSystem, Dim, Language, SignItem};

const SOURCE: &str = r#"Symbol a
Symbol e
Symbol t
Symbol p
Class vowel {a, e}

marker trait V:
trait Special:
    belongs V

trait Form:
    syn:
        slots:
            stem [V]
        feature:
            tense = enum(present, past)?

paradigm FORM:
    case [syn.tense]:
        [past]: PastForm()
        base: DefaultForm()

sign DefaultForm:
    belongs Form
    phon:
        /{$slot.stem}t/
    case:
        $slot.stem == [Special]: irregular()
        base:

sign PastForm:
    belongs Form
    phon:
        /p{$slot.stem}/

sign irregular:
    belongs V
    phon:
        /at/

sign walk:
    belongs V
    phon:
        /e/

sign go:
    belongs Special
    phon:
        /a/

sign caller:
    syn:
        feature:
            tense = enum(present, past)?
    phon:
        /a/
"#;

fn compile(source: &str) -> CompiledSystem {
    let language = Language::parse(source).unwrap();
    let printed = language.dump();
    assert_eq!(Language::parse(&printed).unwrap().dump(), printed);
    compile_system(language).unwrap_or_else(|error| match error {
        conlang_language::CompileSystemError::Validation(report) => panic!(
            "{:?}",
            report
                .diagnostics()
                .iter()
                .filter(|d| d.severity == conlang_language::Severity::Error)
                .collect::<Vec<_>>()
        ),
        error => panic!("{error}"),
    })
}

fn call(system: &CompiledSystem, source: &str) -> SignExpressionEvaluation {
    let caller = system
        .evaluate_sign_expression("caller", &DerivationContext::new())
        .unwrap()
        .value;
    system
        .evaluate_application(&caller, &parse_sign_application_source(source).unwrap())
        .unwrap()
}

fn phon(value: &SignValue) -> String {
    match value {
        SignValue::Applied(token) => token.phon_form().unwrap(),
        SignValue::Stored(sign) => sign
            .sign
            .items
            .iter()
            .find_map(|item| match item {
                SignItem::Def(def) if def.path == "phon" => {
                    Some(def.value.trim_matches('/').to_owned())
                }
                _ => None,
            })
            .unwrap(),
    }
}

#[test]
fn selected_base_is_an_ordinary_partial_sign_and_continuation_is_immutable() {
    let system = compile(SOURCE);
    let selected = call(&system, "FORM()");
    let original = selected.value.clone();
    assert_eq!(
        original.sign_id(),
        &system.language().sign_named("DefaultForm").unwrap().id
    );
    assert_eq!(original.residual_parameters()[0].name, "stem");
    assert!(original.has_free_variables());
    let evaluated = original.clone().into_evaluated().unwrap();
    assert!(system.realize_phon(&evaluated).is_err());
    assert!(selected
        .cases
        .iter()
        .any(|r| r.diagnostic_code == Some("CASE_UNBOUND_PARAMETER")));

    let plain = system
        .apply_arguments(&original, &[SlotFiller::sign("stem", "walk")])
        .unwrap();
    assert_eq!(plain.sign_id(), original.sign_id());
    assert_eq!(phon(&plain), "et");
    let special = system
        .apply_arguments(&original, &[SlotFiller::sign("stem", "go")])
        .unwrap();
    assert_eq!(
        special.sign_id(),
        &system.language().sign_named("irregular").unwrap().id
    );
    assert!(matches!(special, SignValue::Stored(_)));
    assert_eq!(phon(&special), "at");
    assert_eq!(
        system.realize_sign_value(&special).unwrap().input.as_str(),
        "at"
    );
    assert!(system.realize_sign_value(&original).is_err());
    assert_eq!(selected.value, original);
}

#[test]
fn chained_value_calls_resume_the_member_without_reselecting_the_paradigm() {
    let system = compile(SOURCE);
    for (stem, expected) in [("walk", "et"), ("go", "at")] {
        let chained = call(&system, &format!("FORM()(stem: {stem}())"));
        let direct = call(&system, &format!("FORM(stem: {stem}())"));
        assert_eq!(chained.value, direct.value);
        assert_eq!(phon(&chained.value), expected);
        assert_eq!(
            chained
                .cases
                .iter()
                .filter(|r| r.paradigm.is_some() && r.status == CaseBranchStatus::Matched)
                .count(),
            1
        );
    }
    let partial = call(&system, "FORM()").value;
    let past_caller = system
        .evaluate_sign_expression(
            "caller",
            &DerivationContext::new().feature(Dim::Syn, "tense", "past"),
        )
        .unwrap()
        .value;
    let newly_selected = system
        .evaluate_application(
            &past_caller,
            &parse_sign_application_source("FORM(stem: walk())").unwrap(),
        )
        .unwrap();
    assert_eq!(phon(&newly_selected.value), "pe");
    assert_eq!(
        phon(
            &system
                .apply_arguments(&partial, &[SlotFiller::sign("stem", "walk")])
                .unwrap()
        ),
        "et"
    );
}

#[test]
fn slot_value_calls_accept_a_partial_form_and_can_return_a_lexical_sign() {
    let source = format!("{SOURCE}\nsign Apply:\n    syn:\n        slots:\n            form [Form]\n            word [V]\n    phon:\n        /{{$slot.form}}/\n    case:\n        base: $slot.form(stem: {{$slot.word}})\n");
    let system = compile(&source);
    for (stem, expected) in [("walk", "et"), ("go", "at")] {
        let result = call(&system, &format!("Apply(form: FORM(), word: {stem}())"));
        assert!(result.value.is_saturated());
        assert_eq!(phon(&result.value), expected);
    }
}

#[test]
fn unknown_conditions_skip_later_branches_but_known_earlier_matches_win() {
    let source = format!("{SOURCE}\nsign Choice:\n    belongs Form\n    phon:\n        /{{$slot.stem}}/\n    case:\n        $slot.stem == [Special]: go()\n        $self == [Form]: walk()\n        base:\n");
    let system = compile(&source);
    let selected = call(&system, "Choice()");
    assert_eq!(
        selected.value.sign_id(),
        &system.language().sign_named("Choice").unwrap().id
    );
    assert_eq!(selected.cases.len(), 2);
    assert_eq!(
        selected.cases[0].diagnostic_code,
        Some("CASE_UNBOUND_PARAMETER")
    );
    assert_eq!(selected.cases[1].branch, 2);
    let source = source.replace(
        "        $slot.stem == [Special]: go()\n        $self == [Form]: walk()",
        "        $self == [Form]: walk()\n        $slot.stem == [Special]: go()",
    );
    assert_eq!(phon(&call(&compile(&source), "Choice()").value), "e");
}

#[test]
fn missing_required_feature_on_a_supplied_filler_is_still_an_error() {
    let source = format!("{SOURCE}\nsign Read:\n    belongs Form\n    phon:\n        /{{$slot.stem}}/\n    case:\n        $slot.stem.syn.kind == special: go()\n        base:\n\nsign missing:\n    belongs V\n    syn:\n        feature:\n            kind = enum(special, regular)\n    phon:\n        /a/\n");
    let system = compile(&source);
    let partial = call(&system, "Read()");
    assert!(partial.value.has_free_variables());
    let error = system
        .apply_arguments(&partial.value, &[SlotFiller::sign("stem", "missing")])
        .unwrap_err()
        .to_string();
    assert!(error.contains("P75"), "{error}");
    let optional = source.replace(
        "kind = enum(special, regular)",
        "kind = enum(special, regular)?",
    );
    assert_eq!(
        phon(&call(&compile(&optional), "Read()(stem: missing())").value),
        "a"
    );
}

#[test]
fn wrong_arguments_and_missing_callable_values_are_not_fallbacks() {
    let source = format!("{SOURCE}\nsign UnboundCall:\n    syn:\n        slots:\n            form [Form]\n    phon:\n        /a/\n    case:\n        base: $slot.form(stem: walk())\n");
    let system = compile(&source);
    let caller = call(&system, "caller()").value;
    for expression in [
        "FORM()(unknown: walk())",
        "FORM()(stem: walk(), stem: go())",
        "FORM()(stem: walk())(stem: go())",
        "FORM()(stem: caller())",
        "UnboundCall()",
    ] {
        assert!(
            system
                .evaluate_application(&caller, &parse_sign_application_source(expression).unwrap())
                .is_err(),
            "{expression}"
        );
    }
    let typo = source.replace("$slot.form(stem:", "$slot.typo(stem:");
    assert!(compile_system(Language::parse(&typo).unwrap()).is_err());
}

#[test]
fn parser_accepts_only_sign_values_as_callees_and_paradigm_members_stay_named() {
    for expression in [
        "FORM()(stem: walk())",
        "$slot.form(stem: walk())",
        "$self(stem: go())",
        "FORM()()()",
    ] {
        let call = parse_sign_application_source(expression).unwrap();
        let printed = conlang_language::printer::format_sign_application(&call);
        assert_eq!(parse_sign_application_source(&printed).unwrap(), call);
    }
    for expression in [
        "FORM()trailing",
        "FORM(()",
        "(FORM())(stem: walk())",
        "$slot.form.syn.tense()",
        "a + b()",
    ] {
        assert!(
            parse_sign_application_source(expression).is_err(),
            "{expression}"
        );
    }
    for member in ["DefaultForm()()", "$slot.form()", "$self()"] {
        assert!(Language::parse(
            &SOURCE.replace("base: DefaultForm()", &format!("base: {member}"))
        )
        .is_err());
    }
}

#[test]
fn lexical_results_reach_full_derivation_and_phon_projection_with_their_identity() {
    use conlang_language::construction::SlotMap;
    let source = format!("{SOURCE}\nsign Project:\n    syn:\n        slots:\n            word [V]\n    phon:\n        /a/\n        realization:\n            case:\n                base: /{{DefaultForm()(stem: {{$slot.word}}).phon.ret}}/\n");
    let system = compile(&source);
    let expected = &system.language().sign_named("irregular").unwrap().id;
    let derived = system
        .derive(
            "DefaultForm",
            &[SlotFiller::sign("stem", "go")],
            &SlotMap::identity(),
        )
        .unwrap();
    assert_eq!(derived.surface, "at");
    assert_eq!(&derived.token.construction_id, expected);
    assert_eq!(derived.token.sem.construction_id.as_ref(), Some(expected));
    let projected = system
        .derive(
            "Project",
            &[SlotFiller::sign("word", "go")],
            &SlotMap::identity(),
        )
        .unwrap();
    assert_eq!(projected.surface, "at");
    assert!(projected
        .cases
        .iter()
        .any(|r| r.diagnostic_code == Some("CASE_UNBOUND_PARAMETER")));
}

#[test]
fn repeated_application_preserves_bound_arguments_roles_and_source_baseline() {
    let source = format!("{SOURCE}\nsign Pair:\n    syn:\n        slots:\n            left [V]\n            right [V]\n        feature:\n            state = enum(empty, special, regular)\n            state =\n                case:\n                    $slot.right == [Special]: special\n                    $slot.left == [V]: regular\n                    base: empty\n    sem:\n        roles:\n            left [V]\n            right [V]\n            left = {{$slot.left}}\n            right = {{$slot.right}}\n    phon:\n        /{{$slot.left}}{{$slot.right}}/\n");
    let system = compile(&source);
    let partial = call(&system, "Pair(left: walk())").value;
    assert_eq!(
        partial
            .token()
            .unwrap()
            .syn
            .iter()
            .find(|(k, _)| k == "syn.state")
            .unwrap()
            .1,
        "empty"
    );
    let saved = partial.clone();
    for (right, expected) in [("go", "ea"), ("walk", "ee")] {
        let complete = system
            .apply_arguments(&partial, &[SlotFiller::sign("right", right)])
            .unwrap();
        let direct = call(&system, &format!("Pair(left: walk())(right: {right}())")).value;
        assert_eq!(complete, direct);
        assert_eq!(phon(&complete), expected);
        assert_eq!(complete.sign_id(), partial.sign_id());
        let token = complete.token().unwrap();
        assert_eq!(token.fillers.len(), 2);
        assert!(token.sem.role("left").is_some());
        assert!(token.sem.role("right").is_some());
    }
    assert_eq!(partial, saved);
}

#[test]
fn optional_missing_slots_continue_matching_and_self_values_can_be_called() {
    let source = format!("{SOURCE}\nsign Optional:\n    syn:\n        slots:\n            stem [V]?\n    phon:\n        /a/\n    case:\n        $slot.stem == [Special]: go()\n        base: walk()\n");
    let system = compile(&source);
    let optional = call(&system, "Optional()");
    assert_eq!(phon(&optional.value), "e");
    assert!(optional
        .cases
        .iter()
        .all(|r| r.diagnostic_code != Some("CASE_UNBOUND_PARAMETER")));
    let partial = call(&system, "DefaultForm()").value;
    let complete = system
        .evaluate_application(
            &partial,
            &parse_sign_application_source("$self(stem: go())").unwrap(),
        )
        .unwrap();
    assert_eq!(phon(&complete.value), "at");
}

#[test]
fn captured_generic_types_and_private_helpers_work_inside_value_call_targets() {
    let source = format!("{SOURCE}\ntrait Template<T>:\n    sign Part:\n        syn:\n            slots:\n                stem [T]\n        phon:\n            /{{$slot.stem}}/\n    export sign Apply:\n        syn:\n            slots:\n                word [T]\n        phon:\n            /{{$slot.word}}/\n        case:\n            base: Part()(stem: {{$slot.word}})\nsign Owner:\n    belongs Template<V>\n");
    let system = compile(&source);
    let result = call(&system, "Owner.Apply(word: walk())");
    assert_eq!(phon(&result.value), "e");
    let caller = call(&system, "caller()").value;
    assert!(system
        .evaluate_application(
            &caller,
            &parse_sign_application_source("Owner.Part()(stem: walk())").unwrap()
        )
        .is_err());
    assert!(system
        .evaluate_application(
            &caller,
            &parse_sign_application_source("Owner.Apply(word: caller())").unwrap()
        )
        .is_err());
}

#[test]
fn template_and_direct_sign_cases_obey_the_same_partial_base_contract() {
    let body = "    belongs Form\n    phon:\n        /{$slot.stem}t/\n    case:\n        $slot.stem == [Special]: irregular()\n        base:\n";
    let source = format!("{SOURCE}\ntrait Behaviour:\n{body}\nsign FromTrait:\n    belongs Behaviour\n\nsign Direct:\n{body}");
    let system = compile(&source);
    for name in ["FromTrait", "Direct"] {
        let partial = call(&system, &format!("{name}()"));
        assert!(partial.value.has_free_variables());
        assert!(partial
            .cases
            .iter()
            .any(|r| r.diagnostic_code == Some("CASE_UNBOUND_PARAMETER")));
        for (word, expected) in [("walk", "et"), ("go", "at")] {
            assert_eq!(
                phon(
                    &system
                        .apply_arguments(&partial.value, &[SlotFiller::sign("stem", word)])
                        .unwrap()
                ),
                expected
            );
        }
    }
}

#[test]
fn free_argument_aliases_compose_across_calls_and_source_slot_maps() {
    let source = format!("{SOURCE}\nsign Variables:\n    syn:\n        slots:\n            word [V]\n            next [V]\n    phon:\n        /a/\nsign Mapped:\n    belongs Form\n    syn:\n        map stem rename public\n    phon:\n        /{{$slot.stem}}/\n");
    let system = compile(&source);
    let caller = system
        .evaluate_sign_expression("Variables", &DerivationContext::new())
        .unwrap()
        .value;
    for expression in [
        "DefaultForm()(stem: {$slot.word})(word: {$slot.next})",
        "Mapped()(public: {$slot.word})(word: {$slot.next})",
    ] {
        let partial = system
            .evaluate_application(&caller, &parse_sign_application_source(expression).unwrap())
            .unwrap()
            .value;
        assert_eq!(partial.residual_parameters()[0].name, "next");
        let complete = system
            .apply_arguments(&partial, &[SlotFiller::sign("next", "walk")])
            .unwrap();
        assert!(complete.is_saturated());
        assert_eq!(partial.residual_parameters()[0].name, "next");
        assert_eq!(complete.token().unwrap().fillers[0].slot, "stem");
    }
}

#[test]
fn package_visibility_is_enforced_inside_chained_callees_and_arguments() {
    use conlang_language::{
        compile_with_packages_ref, LibraryCatalog, PackageResolver, PackageSources, PackageSpec,
    };
    let package = PackageSources {
        config: "schema = 2\nid = \"test:value-calls\"\nversion = \"1\"\nlayer = \"overlay\"\ncapabilities = [\"traits\", \"signs\"]\ncode = [\"code/main.lang\"]\n".into(),
        code: "Symbol a\nClass vowel {a}\nexport marker trait V:\nexport sign Wrap:\n    syn:\n        slots:\n            stem [V]\n    phon:\n        /{$slot.stem}/\nexport sign word:\n    belongs V\n    phon:\n        /a/\nsign Hidden:\n    syn:\n        slots:\n            stem [V]\n    phon:\n        /{$slot.stem}/\n".into(),
        ..Default::default()
    };
    let catalog = LibraryCatalog::with_packages([package]).unwrap();
    let mut spec = PackageSpec::default().with_root(
        "test:value-calls"
            .parse::<conlang_language::PackageId>()
            .unwrap(),
    );
    spec.aliases
        .insert("English".into(), "test:value-calls".parse().unwrap());
    let packages = catalog.resolve(&spec).unwrap();
    let language = Language::parse("sign caller:\n    phon:\n        /a/\n").unwrap();
    let system = compile_with_packages_ref(&language, &packages).unwrap();
    assert_eq!(
        phon(&call(&system, "English.Wrap()(stem: English.word())").value),
        "a"
    );
    let caller = call(&system, "caller()").value;
    assert!(system
        .evaluate_application(
            &caller,
            &parse_sign_application_source("English.Hidden()(stem: English.word())").unwrap()
        )
        .is_err());
}
