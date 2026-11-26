//! Public CLI evidence for the German and Mandarin authoring tutorials.
use std::path::PathBuf;
use std::process::{Command, Output};

fn preview(language: &str, args: &[&str]) -> Output {
    let source = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join(format!(
        "../../tutorials/{language}-separable-verbs/phrases.lang"
    ));
    Command::new(env!("CARGO_BIN_EXE_conlang"))
        .arg("preview")
        .arg(source)
        .args(args)
        .output()
        .unwrap()
}

fn success(output: Output, surface: &str) -> String {
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let text = String::from_utf8(output.stdout).unwrap();
    assert!(text.contains(&format!("表層: {surface:?}")), "{text}");
    text
}

fn feature(output: &str, key: &str, value: &str) {
    assert!(output.contains(&format!("{key} = {value:?}")), "{output}");
}

#[test]
fn german_finite_clauses_expose_order_and_force() {
    for (clause, surface, force) in [
        ("v2", "er steht heute früh auf", "assertion"),
        ("v1", "steht er heute früh auf", "question"),
        ("verb_final", "dass er heute früh aufsteht", "embedded"),
    ] {
        let output = success(
            preview(
                "german",
                &[
                    "--sign",
                    "Aufstehen",
                    "--slot",
                    "subject=er",
                    "--slot",
                    "middle=early",
                    "--context",
                    &format!("syn.clause={clause}"),
                    "--trace",
                ],
            ),
            surface,
        );
        feature(&output, "sem.sense.core", "GET_UP");
        feature(&output, "sem.role.participant.source", "er");
        feature(&output, "prag.force", force);
        assert!(output.contains("分支"));
    }
    let output = success(
        preview(
            "german",
            &[
                "--sign",
                "Verstehen",
                "--slot",
                "subject=er",
                "--slot",
                "object=es",
                "--context",
                "syn.clause=v2",
            ],
        ),
        "er versteht es",
    );
    feature(&output, "sem.sense.core", "UNDERSTAND");
    for (sign, surface, sense) in [
        (
            "UmfahrenKnockOver",
            "er fährt das Schild um",
            "KNOCK_OVER_WITH_VEHICLE",
        ),
        ("UmfahrenBypass", "er umfährt das Schild", "DRIVE_AROUND"),
    ] {
        let output = success(
            preview(
                "german",
                &[
                    "--sign",
                    sign,
                    "--slot",
                    "subject=er",
                    "--slot",
                    "object=shield",
                    "--context",
                    "syn.clause=v2",
                ],
            ),
            surface,
        );
        feature(&output, "sem.sense.core", sense);
    }
}

#[test]
fn german_nonfinite_forms_and_auxiliaries_reach_the_surface() {
    for (sign, form, surface) in [
        ("AufstehenWord", "zu_infinitive", "aufzustehen"),
        ("AufstehenWord", "participle", "aufgestanden"),
        ("VerstehenWord", "zu_infinitive", "zu verstehen"),
        ("VerstehenWord", "participle", "verstanden"),
    ] {
        let output = success(
            preview(
                "german",
                &[
                    "--sign",
                    sign,
                    "--context",
                    &format!("syn.form={form}"),
                    "--trace",
                ],
            ),
            surface,
        );
        feature(&output, "slot.member.syn.form", form);
    }
    for (sign, surface) in [
        ("AufstehenModal", "er muss aufstehen"),
        ("AufstehenPerfect", "er ist aufgestanden"),
    ] {
        success(
            preview("german", &["--sign", sign, "--slot", "subject=er"]),
            surface,
        );
    }
}

#[test]
fn mandarin_expansions_preserve_participants_and_change_aspect() {
    for (expansion, surface, aspect) in [
        ("bare", "他洗澡", "unmarked"),
        ("perfective", "他洗了澡", "perfective"),
        ("experiential", "他洗過澡", "experiential"),
        ("aab", "他洗洗澡", "unmarked"),
        ("final_le", "他洗澡了", "unmarked"),
    ] {
        let output = success(
            preview(
                "mandarin",
                &[
                    "--sign",
                    "XiZao",
                    "--slot",
                    "actor=ta",
                    "--context",
                    &format!("syn.expansion={expansion}"),
                    "--trace",
                ],
            ),
            surface,
        );
        feature(&output, "sem.feature.aspect", aspect);
        feature(&output, "sem.role.agent.source", "ta");
        if expansion == "final_le" {
            feature(&output, "prag.update", "new_situation");
        }
    }
    success(
        preview(
            "mandarin",
            &[
                "--sign",
                "XiZaoDuration",
                "--slot",
                "actor=ta",
                "--slot",
                "duration=half_hour",
            ],
        ),
        "他洗了半個小時的澡",
    );
    let output = success(
        preview(
            "mandarin",
            &[
                "--sign",
                "JianMian",
                "--slot",
                "actor=wo",
                "--slot",
                "partner=ta",
                "--context",
                "syn.frame=one_meeting",
            ],
        ),
        "我見他一面",
    );
    feature(&output, "sem.role.coparticipant.source", "ta");
    success(
        preview(
            "mandarin",
            &[
                "--sign",
                "JianMianCount",
                "--slot",
                "actor=wo",
                "--slot",
                "partner=ta",
                "--slot",
                "count=three_times",
            ],
        ),
        "我跟他見過三次面",
    );
    let output = success(
        preview(
            "mandarin",
            &[
                "--sign",
                "BangMang",
                "--slot",
                "actor=wo",
                "--slot",
                "beneficiary=ta",
                "--context",
                "syn.frame=internal_de",
            ],
        ),
        "我幫他的忙",
    );
    feature(&output, "sem.role.beneficiary.source", "ta");
}

#[test]
fn malformed_requests_fail_without_returning_a_surface() {
    let cases: &[(&str, &[&str], &str)] = &[
        (
            "german",
            &[
                "--sign",
                "Aufstehen",
                "--slot",
                "subject=er",
                "--context",
                "syn.clause=joined",
            ],
            "outside enum",
        ),
        (
            "german",
            &[
                "--sign",
                "AufstehenWord",
                "--slot",
                "member=aufstehen_zu",
                "--context",
                "syn.form=participle",
            ],
            "conflicting",
        ),
        (
            "german",
            &[
                "--sign",
                "AufstehenPerfect",
                "--slot",
                "subject=er",
                "--slot",
                "predicate=aufstehen_inf",
            ],
            "predicate",
        ),
        (
            "mandarin",
            &[
                "--sign",
                "XiZao",
                "--slot",
                "actor=ta",
                "--context",
                "syn.expansion=abab",
            ],
            "outside enum",
        ),
        (
            "mandarin",
            &[
                "--sign",
                "JianMianBare",
                "--slot",
                "actor=wo",
                "--slot",
                "object=ta",
            ],
            "object",
        ),
        (
            "mandarin",
            &["--sign", "XiZaoDuration", "--slot", "actor=ta"],
            "duration",
        ),
    ];
    for (language, args, diagnostic) in cases {
        let output = preview(language, args);
        assert!(!output.status.success(), "{language}: {args:?}");
        assert!(output.stdout.is_empty());
        let stderr = String::from_utf8(output.stderr).unwrap();
        assert!(
            stderr.contains("推導失敗") && stderr.contains(diagnostic),
            "{stderr}"
        );
    }
}
