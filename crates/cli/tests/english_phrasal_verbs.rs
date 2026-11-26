//! Verify the tutorial through the shipped CLI, including semantic bindings and
//! failed derivations; surface spelling alone does not establish correctness.
use std::path::PathBuf;
use std::process::{Command, Output};

fn preview(sign: &str, object: Option<&str>, order: Option<&str>, trace: bool) -> Output {
    let source = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../tutorials/english-phrasal-verbs/phrases.lang");
    let mut command = Command::new(env!("CARGO_BIN_EXE_conlang"));
    command.arg("preview").arg(source).args(["--sign", sign]);
    if let Some(object) = object {
        command.args(["--slot", &format!("object={object}")]);
    }
    if let Some(order) = order {
        command.args(["--context", &format!("syn.order={order}")]);
    }
    if trace {
        command.arg("--trace");
    }
    command.output().unwrap()
}

fn success(output: Output) -> String {
    assert!(
        output.status.success(),
        "stdout: {}\nstderr: {}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
    String::from_utf8(output.stdout).unwrap()
}

fn assert_feature(output: &str, path: &str, value: &str) {
    assert!(
        output.contains(&format!("{path} = {value:?}")),
        "missing {path} = {value:?}:\n{output}"
    );
}

fn assert_transitive(output: &str, surface: &str, core: &str, object: &str, theme: &str) {
    assert!(output.contains(&format!("表層: {surface:?}")), "{output}");
    assert_feature(output, "sem.sense.core", core);
    assert_feature(output, "sem.role.theme.sense.core", theme);
    assert_feature(output, "sem.role.theme.source", object);
    assert_feature(output, "sem.role.theme.types", "PVObject");
    assert_feature(output, "slot.object.sign", object);
}

fn assert_failure(output: Output, expected: &[&str]) {
    assert!(!output.status.success());
    assert!(output.stdout.is_empty(), "{:?}", output.stdout);
    let stderr = String::from_utf8(output.stderr).unwrap();
    assert!(stderr.contains("推導失敗"), "{stderr}");
    for diagnostic in expected {
        assert!(stderr.contains(diagnostic), "{stderr}");
    }
}

#[test]
fn separable_verbs_preserve_their_sense_and_theme_in_both_orders() {
    for (sign, object, order, surface, core, theme) in [
        (
            "GiveUp",
            "plan",
            "joined",
            "give up the plan",
            "ABANDON",
            "PLAN",
        ),
        (
            "GiveUp",
            "plan",
            "split",
            "give the plan up",
            "ABANDON",
            "PLAN",
        ),
        ("GiveUp", "it", "split", "give it up", "ABANDON", "IT"),
        (
            "PutOff",
            "meeting",
            "joined",
            "put off the meeting",
            "POSTPONE",
            "MEETING",
        ),
        (
            "PutOff",
            "meeting",
            "split",
            "put the meeting off",
            "POSTPONE",
            "MEETING",
        ),
        ("PutOff", "it", "split", "put it off", "POSTPONE", "IT"),
    ] {
        let output = success(preview(sign, Some(object), Some(order), true));
        assert_transitive(&output, surface, core, object, theme);
        assert_feature(&output, "syn.order", order);
        if order == "joined" {
            assert!(output.contains("分支 1: 符合"), "{output}");
            assert!(!output.contains("分支 2: 符合"), "{output}");
        } else {
            assert!(output.contains("分支 1: 未符合"), "{output}");
            assert!(output.contains("分支 2: 符合"), "{output}");
        }
    }
}

#[test]
fn fixed_object_order_and_intransitive_give_up_have_distinct_frames() {
    for (sign, object, surface, core, theme) in [
        (
            "LookAfter",
            "child",
            "look after the child",
            "CARE_FOR",
            "CHILD",
        ),
        ("LookAfter", "her", "look after her", "CARE_FOR", "HER"),
        (
            "PutUpWith",
            "noise",
            "put up with the noise",
            "TOLERATE",
            "NOISE",
        ),
        ("PutUpWith", "it", "put up with it", "TOLERATE", "IT"),
    ] {
        let output = success(preview(sign, Some(object), None, false));
        assert_transitive(&output, surface, core, object, theme);
        assert_feature(&output, "syn.order", "joined");
    }

    let output = success(preview("GiveUpIntransitive", None, None, false));
    assert!(output.contains("表層: \"give up\""), "{output}");
    assert_feature(&output, "sem.sense.core", "STOP_TRYING");
    assert!(!output.contains("sem.role.theme"), "{output}");
    assert!(!output.contains("slot.object"), "{output}");
}

#[test]
fn weak_pronouns_cannot_use_the_joined_branch_or_fall_back_to_split() {
    for sign in ["GiveUp", "PutOff"] {
        assert_failure(
            preview(sign, Some("it"), Some("joined"), true),
            &[
                "slot \"object\"",
                "feature \"form\"",
                "weak_pronoun",
                "full",
            ],
        );
    }
}

#[test]
fn fixed_orders_and_required_inputs_are_enforced() {
    for (sign, object) in [("LookAfter", "child"), ("PutUpWith", "noise")] {
        assert_failure(
            preview(sign, Some(object), Some("split"), false),
            &["Syn.order", "\"split\"", "outside enum(joined)"],
        );
    }
    for (sign, object) in [("GiveUp", "plan"), ("PutOff", "meeting")] {
        assert_failure(
            preview(sign, Some(object), None, false),
            &["$self.syn.order", "has no value"],
        );
        assert_failure(
            preview(sign, None, Some("split"), false),
            &["required slot(s)", "object"],
        );
    }
}
