use conlang_language::construction::{SlotFiller, SlotMap};
use conlang_language::{compile_system, DerivationContext, Dim, Language};

const PRELUDE: &str =
    "Feature type(vowel, consonant)\nSymbol a [vowel]\nSymbol b [vowel]\nSymbol c [vowel]\n";
const WORD: &str = "\ntrait Parts:\n    phon:\n        parts:\n            head\n            tail\nsign word:\n    belongs Parts\n    Parts\n    phon:\n        parts:\n            head = /a/\n            tail = /b/\n";

fn outer(template: &str, constraints: &str) -> String {
    format!("{PRELUDE}{WORD}\nsign Outer:\n    syn:\n        slots:\n            word [Parts]\n{constraints}    phon:\n        /{template}/\n")
}

fn compile_error(source: &str, expected: &str) {
    let error = match Language::parse(source) {
        Err(error) => error.to_string(),
        Ok(language) => match compile_system(language).unwrap_err() {
            conlang_language::CompileSystemError::Validation(report) => report
                .diagnostics()
                .iter()
                .filter(|d| d.severity == conlang_language::diagnostic::Severity::Error)
                .map(|d| format!("{}: {}", d.code, d.message))
                .collect::<Vec<_>>()
                .join("\n"),
            error => error.to_string(),
        },
    };
    assert!(error.contains(expected), "expected {expected}: {error}");
}

fn compile(source: &str) -> conlang_language::CompiledSystem {
    compile_system(Language::parse(source).unwrap()).unwrap_or_else(|error| match error {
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

#[test]
fn distinct_occurrences_do_not_share_context_or_selection() {
    let source = format!(
        "{PRELUDE}{}",
        r#"
trait Parts:
    syn:
        feature:
            position = enum(split, joined)
    phon:
        parts:
            head = /a/
            tail = /b/
sign word:
    belongs Parts
    Parts
    case [syn.position]:
        [joined]:
            phon:
                parts:
                    head = //
                    tail = /ba/
        base:
sign Outer:
    syn:
        slots:
            one [Parts]
            two [Parts]
        slot_features:
            one.position = split
            two.position = joined
    phon:
        /{$slot.one[head]}{$slot.two[head]}c{$slot.one[tail]}{$slot.two[tail]}/
"#
    );
    let system = compile(&source);
    let result = system
        .derive(
            "Outer",
            &[
                SlotFiller::sign("one", "word"),
                SlotFiller::sign("two", "word"),
            ],
            &SlotMap::identity(),
        )
        .unwrap();
    assert_eq!(result.surface, "acbba");
    assert_eq!(
        result.token.fillers[0]
            .syn
            .iter()
            .find(|(key, _)| key == "syn.position")
            .unwrap()
            .1,
        "split"
    );
    assert_eq!(
        result.token.fillers[1]
            .syn
            .iter()
            .find(|(key, _)| key == "syn.position")
            .unwrap()
            .1,
        "joined"
    );
}

#[test]
fn consumer_features_wait_for_final_child_and_cycles_do_not_choose_base() {
    let source = format!(
        "{PRELUDE}{}",
        r#"
trait Parts:
    syn:
        feature:
            position = enum(split, joined)
    sem:
        feature:
            form = enum(split, joined)
            form =
                case [syn.position]:
                    [joined]: joined
                    base: split
    phon:
        parts:
            head = /a/
sign word:
    belongs Parts
    Parts
sign Outer:
    syn:
        slots:
            word [Parts]
    sem:
        feature:
            observed = enum(split, joined)
            observed => $slot.word.sem.form
    phon:
        /{$slot.word[head]}/
    case:
        base:
            syn:
                slot_features:
                    word.position = joined
"#
    );
    let system = compile(&source);
    let result = system
        .derive(
            "Outer",
            &[SlotFiller::sign("word", "word")],
            &SlotMap::identity(),
        )
        .unwrap();
    assert_eq!(
        result
            .token
            .sem
            .features
            .get("observed")
            .map(String::as_str),
        Some("joined")
    );
    let sequential = source.clone() + "    case [sem.observed]:\n        [joined]:\n            phon:\n                /b/\n        base:\n";
    assert_eq!(
        compile(&sequential)
            .derive(
                "Outer",
                &[SlotFiller::sign("word", "word")],
                &SlotMap::identity()
            )
            .unwrap()
            .surface,
        "b"
    );
    let literal = source.replace("observed => $slot.word.sem.form", "observed => $slot.word.sem.form\n            literal = enum(observed)\n            literal => observed")
        .replace("    case:\n        base:\n", "    case [sem.literal]:\n        [observed]:\n") + "        base:\n";
    assert_eq!(
        compile(&literal)
            .derive(
                "Outer",
                &[SlotFiller::sign("word", "word")],
                &SlotMap::identity()
            )
            .unwrap()
            .surface,
        "a"
    );
    let indirect_cycle = source.replace(
        "    case:\n        base:\n",
        "    case [sem.observed]:\n        [joined]:\n",
    ) + "        base:\n";
    assert!(compile(&indirect_cycle)
        .derive(
            "Outer",
            &[SlotFiller::sign("word", "word")],
            &SlotMap::identity()
        )
        .unwrap_err()
        .to_string()
        .contains("PHON_PART_CONTEXT_CYCLE"));
    let cyclic = source.replace(
        "    case:\n        base:\n            syn:",
        "    case:\n        $slot.word.sem.form == joined:\n            syn:",
    ) + "        base:\n";
    let system = compile(&cyclic);
    assert!(system
        .derive(
            "Outer",
            &[SlotFiller::sign("word", "word")],
            &SlotMap::identity()
        )
        .unwrap_err()
        .to_string()
        .contains("PHON_PART_CONTEXT_CYCLE"));
}

#[test]
fn derived_occurrence_reselects_from_its_unselected_source() {
    let source = format!(
        "{PRELUDE}{}",
        r#"
trait Parts:
    syn:
        feature:
            position = enum(split, joined)?
    phon:
        parts:
            head
sign word:
    belongs Parts
    Parts
    phon:
        /{$self[head]}/
    case [syn.position]:
        [joined]:
            phon:
                parts:
                    head = /b/
        base:
            phon:
                parts:
                    head = /a/
sign Outer:
    syn:
        slots:
            word [Parts]
        slot_features:
            word.position = joined
    phon:
        /{$slot.word[head]}/
"#
    );
    let system = compile(&source);
    let word = system.derive("word", &[], &SlotMap::identity()).unwrap();
    assert_eq!(word.surface, "a");
    let derived = system
        .derive(
            "Outer",
            &[SlotFiller::token("word", &word.token)],
            &SlotMap::identity(),
        )
        .unwrap();
    let stored = system
        .derive(
            "Outer",
            &[SlotFiller::sign("word", "word")],
            &SlotMap::identity(),
        )
        .unwrap();
    assert_eq!(derived.surface, "b");
    assert_eq!(derived.surface, stored.surface);
    assert_eq!(word.token.phon_part("head").unwrap().text, "a");
}

#[test]
fn generic_trait_and_selected_values_share_the_part_interface() {
    let source = format!("{PRELUDE}{WORD}{}", r#"
trait Reader<T: Parts>:
    syn:
        slots:
            word [T]
    phon:
        /{$slot.word[tail]}{$slot.word[head]}/
sign Outer:
    belongs Reader<T=Parts>
    Reader
paradigm Pick:
    case [syn.pick]:
        base: word()
sign caller:
    syn:
        feature:
            pick = enum(word)
            pick = word
    phon:
        /c/
"#).replace("sign word:", "sign word:\n    syn:\n        feature:\n            pick = enum(word)\n            pick = word");
    let system = compile(&source);
    let caller = system
        .evaluate_sign_expression("caller", &DerivationContext::new())
        .unwrap()
        .value;
    let chosen = system
        .evaluate_application(
            &caller,
            &conlang_language::parser::parse_sign_application_source("Pick()").unwrap(),
        )
        .unwrap();
    assert_eq!(
        system
            .realize_sign_part(&chosen.value, "head")
            .unwrap()
            .text,
        "a"
    );
    assert!(system
        .realize_sign_value(&chosen.value)
        .unwrap_err()
        .to_string()
        .contains("PHON_WHOLE_UNDEFINED"));
    let outer = system
        .evaluate_application(
            &chosen.value,
            &conlang_language::parser::parse_sign_application_source("Outer(word: {$self})")
                .unwrap(),
        )
        .unwrap();
    assert_eq!(
        system
            .realize_sign_value(&outer.value)
            .unwrap()
            .input
            .as_str(),
        "ba"
    );
}

#[test]
fn same_sign_nested_in_an_argument_is_not_an_application_cycle() {
    let source = format!("{PRELUDE}\ntrait Parts:\n    phon:\n        parts:\n            head\n            tail\nsign word:\n    belongs Parts\n    Parts\n    phon:\n        parts:\n            head = /pi/\n            tail = /pìs/\n        /{{$self[head]}}{{$self[tail]}}/\nsign Dim:\n    belongs Parts\n    Parts\n    syn:\n        slots:\n            noun [Parts]\n    phon:\n        parts:\n            head = /{{$slot.noun[head]}}/\n            tail = /{{$slot.noun[head]}}{{$slot.noun[tail]}}/\n        /{{$self[head]}}{{$self[tail]}}/\n");
    let system = compile(&source);
    let word = system
        .evaluate_sign_expression("word", &DerivationContext::new())
        .unwrap()
        .value;
    let realize = |call: &str| {
        let applied = system
            .evaluate_application(
                &word,
                &conlang_language::parser::parse_sign_application_source(call).unwrap(),
            )
            .unwrap();
        system.realize_sign_value(&applied.value).unwrap().input
    };
    assert_eq!(realize("Dim(noun: word())").as_str(), "pipipìs");
    assert_eq!(realize("Dim(noun: Dim(noun: word()))").as_str(), "pipipipìs");
}

#[test]
fn realization_positions_and_trace_follow_the_selected_template() {
    let source = outer("{$slot.word[head]}c{$slot.word[tail]}", "        constraints:\n            adjacent($slot.word[head], $slot.word[tail])\n")
        + "        realization:\n            case:\n                base: /{$slot.word[tail]}+{$slot.word[head]}/\n";
    let system = compile(&source);
    let result = system
        .derive(
            "Outer",
            &[SlotFiller::sign("word", "word")],
            &SlotMap::identity(),
        )
        .unwrap();
    assert_eq!(result.surface, "b+a");
    assert_eq!(result.token.phon_material().unwrap().text, "b+a");
    assert_eq!(
        result
            .realization
            .material
            .unwrap()
            .emissions
            .last()
            .unwrap()
            .reference,
        "$slot.word[head]"
    );
}

#[test]
fn all_required_parts_and_roles_are_validated_even_if_not_pronounced() {
    let source = outer("{$slot.word[head]}", "").replace("tail = /b/", "tail")
        .replace("sign word:", "sign word:\n    syn:\n        feature:\n            flag = enum(on, off)\n            flag = off")
        .replace("sign Outer:", "    case [syn.flag]:\n        [on]:\n            phon:\n                parts:\n                    tail = /b/\n        base:\nsign Outer:");
    // A non-selected branch cannot supply a missing part.
    let system = compile(&source);
    assert!(system
        .derive(
            "Outer",
            &[SlotFiller::sign("word", "word")],
            &SlotMap::identity()
        )
        .unwrap_err()
        .to_string()
        .contains("PHON_PART_UNBOUND"));
    let source = outer("{$slot.word[head]}", "").replace(
        "sign word:",
        "sign word:\n    sem:\n        roles:\n            required [Parts]",
    );
    let system = compile(&source);
    assert!(system
        .derive(
            "Outer",
            &[SlotFiller::sign("word", "word")],
            &SlotMap::identity()
        )
        .is_err());
    compile_error(&format!("{PRELUDE}{WORD}\n    case:\n        base:\n            phon:\n                parts:\n                    extra = /c/\n"), "PHON_PART_INTERFACE_MISMATCH");
}

#[test]
fn named_parts_roundtrip_and_whole() {
    let source = format!("{PRELUDE}\ntrait Parts:\n    phon:\n        parts:\n            head\n            tail\nsign word:\n    belongs Parts\n    Parts\n    phon:\n        parts:\n            head = /a/\n            tail = /b/\n        /{{$self[head]}}{{$self[tail]}}/\n");
    let language = Language::parse(&source).unwrap();
    let canonical = language.dump();
    assert_eq!(Language::parse(&canonical).unwrap().dump(), canonical);
    let system = compile_system(language).unwrap();
    let result = system.derive("word", &[], &SlotMap::identity()).unwrap();
    assert_eq!(result.surface, "ab");
    assert_eq!(result.token.phon_part("head").unwrap().text, "a");
    let forward = compile(&source.replace("head = /a/", "head = /{$self[tail]}a/"));
    let result = forward.derive("word", &[], &SlotMap::identity()).unwrap();
    assert_eq!(result.surface, "bab");
    assert_eq!(result.token.phon_part("head").unwrap().text, "ba");
}

#[test]
fn outer_repeats_parts_without_repeating_predicate() {
    let source = format!("{PRELUDE}\ntrait Parts:\n    phon:\n        parts:\n            head\n            tail\nsign word:\n    belongs Parts\n    Parts\n    sem:\n        senses:\n            core = BATHE\n    phon:\n        parts:\n            head = /a/\n            tail = /b/\nsign Outer:\n    syn:\n        slots:\n            word [Parts]\n    sem:\n        roles:\n            predicate [Parts]\n            predicate = {{$slot.word}}\n    phon:\n        /{{$slot.word[head]}}{{$slot.word[head]}}{{$slot.word[tail]}}/\n");
    let system = compile_system(Language::parse(&source).unwrap()).unwrap();
    let result = system
        .derive(
            "Outer",
            &[SlotFiller::sign("word", "word")],
            &SlotMap::identity(),
        )
        .unwrap();
    assert_eq!(result.surface, "aab");
    assert_eq!(result.token.sem.roles.len(), 1);
    let emissions = &result.token.phon_material().unwrap().emissions;
    let heads: Vec<_> = emissions
        .iter()
        .filter(|e| e.reference == "$slot.word[head]" && e.owner_path.is_empty())
        .collect();
    assert_eq!(heads.len(), 2);
    assert_eq!(heads[0].source_sign, heads[1].source_sign);
    assert_ne!(heads[0].start, heads[1].start);
}

#[test]
fn consumer_context_selects_producer_parts() {
    let source = format!("{PRELUDE}\ntrait Parts:\n    syn:\n        feature:\n            position = enum(split, joined)\n    phon:\n        parts:\n            left\n            right\nsign word:\n    belongs Parts\n    Parts\n    phon:\n        parts:\n            left = /a/\n            right = /b/\n    case [syn.position]:\n        [joined]:\n            phon:\n                parts:\n                    left = //\n                    right = /ba/\n        base:\nsign Outer:\n    syn:\n        slots:\n            word [Parts]\n        feature:\n            position = enum(split, joined)\n    phon:\n        /{{$slot.word[left]}}c{{$slot.word[right]}}/\n    case [syn.position]:\n        [joined]:\n            syn:\n                slot_features:\n                    word.position = joined\n        base:\n            syn:\n                slot_features:\n                    word.position = split\n");
    let system = compile_system(Language::parse(&source).unwrap()).unwrap();
    for (position, expected) in [("split", "acb"), ("joined", "cba")] {
        let result = system
            .derive_with_context(
                "Outer",
                &[SlotFiller::sign("word", "word")],
                &SlotMap::identity(),
                DerivationContext::new().feature(Dim::Syn, "position", position),
            )
            .unwrap();
        assert_eq!(result.surface, expected);
    }
    assert!(system.effective_language().sign_named("word").unwrap().items.iter().all(|item| !matches!(item, conlang_language::SignItem::FeatureValue(value) if value.name == "position")));
}

#[test]
fn english_german_mandarin_complete_derivations() {
    let system = compile_system(
        Language::parse(include_str!("../../../tutorials/phon-parts/phrases.lang")).unwrap(),
    )
    .unwrap();
    for (verb, object, order, expected) in [
        ("GiveUpLexeme", "plan", "joined", "give up the plan"),
        ("GiveUpLexeme", "plan", "split", "give the plan up"),
        ("GiveUpLexeme", "it", "split", "give it up"),
        ("PutOffLexeme", "meeting", "split", "put the meeting off"),
    ] {
        let result = system
            .derive_with_context(
                "ParticleVP",
                &[
                    SlotFiller::sign("verb", verb),
                    SlotFiller::sign("object", object),
                ],
                &SlotMap::identity(),
                DerivationContext::new().feature(Dim::Syn, "order", order),
            )
            .unwrap();
        assert_eq!(result.surface, expected);
        assert_eq!(result.token.sem.roles.len(), 2);
    }
    assert!(system
        .derive_with_context(
            "ParticleVP",
            &[
                SlotFiller::sign("verb", "GiveUpLexeme"),
                SlotFiller::sign("object", "it")
            ],
            &SlotMap::identity(),
            DerivationContext::new().feature(Dim::Syn, "order", "joined")
        )
        .is_err());
    assert!(system
        .derive_with_context(
            "ParticleVP",
            &[
                SlotFiller::sign("verb", "LookAfter"),
                SlotFiller::sign("object", "it")
            ],
            &SlotMap::identity(),
            DerivationContext::new().feature(Dim::Syn, "order", "split")
        )
        .is_err());
    for (position, expected) in [
        ("v2", "er steht heute früh auf"),
        ("v1", "steht er heute früh auf"),
        ("final", "dass er heute früh aufsteht"),
    ] {
        let result = system
            .derive_with_context(
                "DEClause",
                &[
                    SlotFiller::sign("verb", "Aufstehen3sg"),
                    SlotFiller::sign("subject", "er"),
                    SlotFiller::sign("middle", "early"),
                ],
                &SlotMap::identity(),
                DerivationContext::new().feature(Dim::Syn, "position", position),
            )
            .unwrap();
        assert_eq!(result.surface, expected);
    }
    for (expansion, expected) in [
        ("bare", "他洗澡"),
        ("perfective", "他洗了澡"),
        ("aab", "他洗洗澡"),
    ] {
        let result = system
            .derive_with_context(
                "Bathing",
                &[
                    SlotFiller::sign("actor", "ta"),
                    SlotFiller::sign("word", "XiZaoLexeme"),
                ],
                &SlotMap::identity(),
                DerivationContext::new().feature(Dim::Syn, "expansion", expansion),
            )
            .unwrap();
        assert_eq!(result.surface, expected);
        assert_eq!(result.token.sem.roles.len(), 2);
        assert_eq!(
            result
                .token
                .sem
                .features
                .get("event_size")
                .map(String::as_str),
            Some(if expansion == "aab" {
                "delimitative"
            } else {
                "unmarked"
            })
        );
    }
}

#[test]
fn missing_whole_is_distinct_from_an_empty_part() {
    let system = compile_system(Language::parse(&outer("{$slot.word}", "")).unwrap()).unwrap();
    let error = system
        .derive(
            "Outer",
            &[SlotFiller::sign("word", "word")],
            &SlotMap::identity(),
        )
        .unwrap_err();
    assert!(
        error.to_string().contains("PHON_WHOLE_UNDEFINED"),
        "{error}"
    );
    let source = outer("{$slot.word[head]}", "").replace("head = /a/", "head = //");
    let system = compile_system(Language::parse(&source).unwrap()).unwrap();
    assert_eq!(
        system
            .derive(
                "Outer",
                &[SlotFiller::sign("word", "word")],
                &SlotMap::identity()
            )
            .unwrap()
            .realization
            .input
            .as_str(),
        ""
    );
}

#[test]
fn named_selectors_are_closed_and_statically_typed() {
    for selector in [
        "$slot.word[0]",
        "$slot.word[]",
        "$slot.word[\"head\"]",
        "$slot.word[$slot.key]",
        "$slot.word[head][0]",
        "$slot.word[head:tail]",
    ] {
        compile_error(
            &outer(&format!("{{{selector}}}"), ""),
            "PHON_PART_INVALID_SELECTOR",
        );
    }
    compile_error(
        &outer("{$slot.word[unknown]}", ""),
        "PHON_PART_INTERFACE_MISMATCH",
    );
    compile_error(
        &outer("{$slot.word[head]}", "").replace("word [Parts]", "word [*]"),
        "PHON_PART_INTERFACE_MISMATCH",
    );
    compile_error(&format!("{PRELUDE}\nsign word:\n    phon:\n        parts:\n            head = /a/\n            head = /b/\n"), "PHON_PART_DUPLICATE");
    compile_error(
        &format!("{PRELUDE}{WORD}")
            .replace("head = /a/", "head = /{$self[tail]}/")
            .replace("tail = /b/", "tail = /{$self[head]}/"),
        "PHON_PART_CYCLE",
    );
    compile_error(
        &format!("{PRELUDE}{WORD}").replace("head = /a/", "head"),
        "PHON_PART_UNBOUND",
    );
}

#[test]
fn new_position_constraints_use_actual_material_and_refuse_ambiguous_positions() {
    let constraints =
        "        constraints:\n            adjacent($slot.word[head], $slot.word[tail])\n";
    for (template, expected) in [
        ("{$slot.word[head]}+{$slot.word[tail]}", None),
        (
            "{$slot.word[head]}c{$slot.word[tail]}",
            Some("PHON_FORM_POSITION_CONFLICT"),
        ),
        (
            "{$slot.word[head]}{$slot.word[head]}{$slot.word[tail]}",
            Some("PHON_FORM_POSITION_AMBIGUOUS"),
        ),
        ("{$slot.word[head]}", Some("PHON_FORM_POSITION_MISSING")),
    ] {
        let system =
            compile_system(Language::parse(&outer(template, constraints)).unwrap()).unwrap();
        let result = system.derive(
            "Outer",
            &[SlotFiller::sign("word", "word")],
            &SlotMap::identity(),
        );
        match expected {
            None => {
                assert!(result.is_ok(), "{result:?}");
            }
            Some(code) => assert!(result.unwrap_err().to_string().contains(code)),
        }
    }
    let before = "        constraints:\n            before($slot.word[head], $slot.word[tail])\n";
    for (template, allowed) in [
        ("{$slot.word[head]} {$slot.word[tail]}", true),
        ("{$slot.word[tail]} {$slot.word[head]}", false),
    ] {
        let result = compile(&outer(template, before)).derive(
            "Outer",
            &[SlotFiller::sign("word", "word")],
            &SlotMap::identity(),
        );
        assert_eq!(result.is_ok(), allowed);
        if !allowed {
            assert!(result
                .unwrap_err()
                .to_string()
                .contains("PHON_FORM_POSITION_CONFLICT"));
        }
    }
    let empty = outer("{$slot.word[head]}{$slot.word[tail]}", constraints)
        .replace("head = /a/", "head = //");
    assert!(compile(&empty)
        .derive(
            "Outer",
            &[SlotFiller::sign("word", "word")],
            &SlotMap::identity()
        )
        .unwrap_err()
        .to_string()
        .contains("PHON_FORM_POSITION_MISSING"));
}

#[test]
fn unused_parts_are_not_appended_and_whole_plus_part_is_explicit() {
    let source = outer("{$slot.word[head]}", "");
    let system = compile_system(Language::parse(&source).unwrap()).unwrap();
    assert_eq!(
        system
            .derive(
                "Outer",
                &[SlotFiller::sign("word", "word")],
                &SlotMap::identity()
            )
            .unwrap()
            .surface,
        "a"
    );
    let source = outer("{$slot.word}{$slot.word[head]}", "").replace(
        "tail = /b/",
        "tail = /b/\n        /{$self[head]}{$self[tail]}/",
    );
    let system = compile_system(Language::parse(&source).unwrap()).unwrap();
    assert_eq!(
        system
            .derive(
                "Outer",
                &[SlotFiller::sign("word", "word")],
                &SlotMap::identity()
            )
            .unwrap()
            .surface,
        "aba"
    );
}

#[test]
fn parts_cannot_skip_required_slots_or_owner_phon_scope() {
    let source = outer("{$slot.word[head]}", "").replace(
        "sign word:",
        "sign word:\n    syn:\n        slots:\n            required [Parts]",
    );
    let system = compile_system(Language::parse(&source).unwrap()).unwrap();
    assert!(system
        .derive(
            "Outer",
            &[SlotFiller::sign("word", "word")],
            &SlotMap::identity()
        )
        .is_err());
    compile_error(
        &format!("{PRELUDE}{WORD}").replace("tail = /b/", "tail = /b/\n        a => b"),
        "PHON_PART_RULE_SCOPE_UNDEFINED",
    );
}

#[test]
fn concrete_slot_types_and_reexports_preserve_source_chain() {
    let source = format!("{PRELUDE}{WORD}\nsign Middle:\n    syn:\n        slots:\n            word [Parts]\n    phon:\n        parts:\n            front = /{{$slot.word[head]}}/\n            back = /{{$slot.word[tail]}}/\n        /{{$self[front]}}{{$self[back]}}/\nsign Outer:\n    syn:\n        slots:\n            middle [Middle]\n    phon:\n        /{{$slot.middle[back]}}{{$slot.middle[front]}}/\n");
    let system = compile_system(Language::parse(&source).unwrap()).unwrap();
    let middle = system
        .derive(
            "Middle",
            &[SlotFiller::sign("word", "word")],
            &SlotMap::identity(),
        )
        .unwrap();
    let result = system
        .derive(
            "Outer",
            &[SlotFiller::token("middle", &middle.token)],
            &SlotMap::identity(),
        )
        .unwrap();
    assert_eq!(result.surface, "ba");
    assert!(result
        .token
        .phon_material()
        .unwrap()
        .emissions
        .iter()
        .any(|e| e.reference == "$slot.word[head]" && e.owner_path == ["middle"]));
}

#[test]
fn child_inflection_precedes_parts_and_global_phonology_runs_after_composition() {
    let source = format!(
        "{PRELUDE}{}",
        r#"
global trait Sound:
    phon:
        b => a
        c => b
trait Parts:
    phon:
        parts:
            head
            tail
sign stem:
    phon:
        /a/
        realization:
            case:
                base:
                    a => c
sign Word:
    belongs Parts
    Parts
    syn:
        slots:
            stem [*]
    phon:
        parts:
            head = /{$slot.stem}/
            tail = /b/
        /{$self[head]}{$self[tail]}/
sign Outer:
    syn:
        slots:
            word [Parts]
    phon:
        /{$slot.word[head]}{$slot.word[tail]}/
"#
    );
    let system = compile(&source);
    let word = system
        .derive(
            "Word",
            &[SlotFiller::sign("stem", "stem")],
            &SlotMap::identity(),
        )
        .unwrap();
    assert_eq!(word.token.phon_part("head").unwrap().text, "c");
    assert_eq!(word.surface, "ba");
    let result = system
        .derive(
            "Outer",
            &[SlotFiller::token("word", &word.token)],
            &SlotMap::identity(),
        )
        .unwrap();
    assert_eq!(result.realization.input.as_str(), "cb");
    assert_eq!(result.surface, "ba");
    assert_eq!(word.token.phon_part("head").unwrap().text, "c");
}

#[test]
fn nested_generic_members_publish_parts_through_captured_bounds() {
    let source = format!(
        "{PRELUDE}{WORD}{}",
        r#"
trait Scope<T: Parts>:
    export sign Reader:
        syn:
            slots:
                word [T]
        phon:
            /{$slot.word[head]}{$slot.word[tail]}/
sign Container:
    belongs Scope<Parts>
"#
    );
    let system = compile(&source);
    assert_eq!(
        system
            .derive(
                "Container.Reader",
                &[SlotFiller::sign("word", "word")],
                &SlotMap::identity()
            )
            .unwrap()
            .surface,
        "ab"
    );
}

#[test]
fn multiple_part_blocks_roundtrip_without_merging_source_nodes() {
    let source = format!("{PRELUDE}\nsign word:\n    phon:\n        parts:\n            head = /a/\n        parts:\n            head = /b/\n        /{{$self[head]}}/\n");
    let document =
        conlang_language::LanguageDocument::import_new_root(&source, "parts:blocks").unwrap();
    let (source, ids) = document.dump_pair().unwrap();
    assert_eq!(
        conlang_language::LanguageDocument::open(&source, &ids).unwrap(),
        document
    );
    assert_eq!(
        document
            .identities()
            .nodes
            .iter()
            .filter(|n| n.kind == conlang_language::NodeKind::PhonPart)
            .count(),
        2
    );
    assert_eq!(
        compile(&source)
            .derive("word", &[], &SlotMap::identity())
            .unwrap()
            .surface,
        "b"
    );
    let result =
        conlang_language::compile_document(&document, &conlang_language::LibrarySpec::default())
            .unwrap()
            .derive("word", &[], &SlotMap::identity())
            .unwrap();
    assert_eq!(
        result.token.phon_material().unwrap().emissions[0]
            .shadowed_definitions
            .len(),
        1
    );
}

#[test]
fn package_parts_keep_source_namespace_and_follow_package_source_changes() {
    use conlang_language::{LibraryCatalog, PackageResolver, PackageSources, PackageSpec};
    for (head, expected) in [("a", "ab"), ("c", "cb")] {
        let code = format!("{PRELUDE}{WORD}")
            .replace("trait Parts:", "export trait Parts:")
            .replace("sign word:", "export sign word:")
            .replace("head = /a/", &format!("head = /{head}/"));
        let catalog = LibraryCatalog::with_packages([PackageSources {
            config: "schema = 2\nid = \"natural:parts\"\nversion = \"1\"\nlayer = \"overlay\"\ncapabilities = [\"traits\", \"signs\"]\ncode = [\"code/main.lang\"]\n".into(),
            code, ..Default::default()
        }]).unwrap();
        let mut spec = PackageSpec::default().with_root(
            "natural:parts"
                .parse::<conlang_language::PackageId>()
                .unwrap(),
        );
        spec.aliases
            .insert("PartsLib".into(), "natural:parts".parse().unwrap());
        let packages = catalog.resolve(&spec).unwrap();
        let source = Language::parse("sign Outer:\n    syn:\n        slots:\n            word [PartsLib.Parts]\n    phon:\n        /{$slot.word[head]}{$slot.word[tail]}/\n").unwrap();
        let system = conlang_language::compile_with_packages_ref(&source, &packages).unwrap();
        let result = system
            .derive(
                "Outer",
                &[SlotFiller::sign("word", "PartsLib.word")],
                &SlotMap::identity(),
            )
            .unwrap();
        assert_eq!(result.surface, expected);
        assert!(result
            .token
            .phon_material()
            .unwrap()
            .emissions
            .iter()
            .all(|e| matches!(
                e.definition_id.as_ref().map(|id| &id.namespace),
                Some(conlang_language::IdentityNamespace::Library(_))
            )));
    }
}
