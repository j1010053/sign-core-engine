use std::path::PathBuf;
use std::process::{Command, Output};

fn preview(args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_conlang"))
        .arg("preview")
        .arg(
            PathBuf::from(env!("CARGO_MANIFEST_DIR"))
                .join("../../tutorials/phon-parts/phrases.lang"),
        )
        .args(args)
        .output()
        .unwrap()
}

fn success(args: &[&str], surface: &str) -> String {
    let output = preview(args);
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let text = String::from_utf8(output.stdout).unwrap();
    assert!(text.contains(&format!("表層: {surface:?}")), "{text}");
    assert!(text.contains("形式部分"), "{text}");
    assert!(!text.contains("節點 未綁定"), "{text}");
    text
}

#[test]
fn english_parts_reach_cli_surface_and_identity_trace() {
    for (order, surface) in [
        ("joined", "give up the plan"),
        ("split", "give the plan up"),
    ] {
        let text = success(
            &[
                "--sign",
                "ParticleVP",
                "--slot",
                "verb=GiveUpLexeme",
                "--slot",
                "object=plan",
                "--context",
                &format!("syn.order={order}"),
                "--trace",
            ],
            surface,
        );
        assert!(text.contains("$slot.verb[head]"));
        assert!(text.contains("$slot.verb[particle]"));
    }
}

#[test]
fn german_context_is_passed_before_parts_are_selected() {
    for (position, surface) in [
        ("v2", "er steht heute früh auf"),
        ("v1", "steht er heute früh auf"),
        ("final", "dass er heute früh aufsteht"),
    ] {
        success(
            &[
                "--sign",
                "DEClause",
                "--slot",
                "verb=Aufstehen3sg",
                "--slot",
                "subject=er",
                "--slot",
                "middle=early",
                "--context",
                &format!("syn.position={position}"),
                "--trace",
            ],
            surface,
        );
    }
}

#[test]
fn mandarin_repetition_keeps_one_predicate_and_two_head_positions() {
    let text = success(
        &[
            "--sign",
            "Bathing",
            "--slot",
            "actor=ta",
            "--slot",
            "word=XiZaoLexeme",
            "--context",
            "syn.expansion=aab",
            "--trace",
        ],
        "他洗洗澡",
    );
    assert_eq!(text.matches("形式部分 $slot.word[head]").count(), 2);
    assert!(text.contains("sem.feature.event_size = \"delimitative\""));
}

#[test]
fn invalid_separation_has_no_surface() {
    for verb in ["GiveUpLexeme", "LookAfter"] {
        let output = preview(&[
            "--sign",
            "ParticleVP",
            "--slot",
            &format!("verb={verb}"),
            "--slot",
            "object=it",
            "--context",
            "syn.order=joined",
        ]);
        assert!(!output.status.success());
        assert!(!String::from_utf8_lossy(&output.stdout).contains("表層:"));
    }
}
