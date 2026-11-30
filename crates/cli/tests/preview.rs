//! Exercise the shipped executable, including source edits and exit status.
use std::path::PathBuf;
use std::process::{Command, Output};
use std::sync::atomic::{AtomicUsize, Ordering};

const SOURCE: &str = r#"Symbol a
Symbol e
Class vowel {a, e}

sign root:
    phon:
        /a/
    sem:
        senses:
            core = FIRST

sign Form:
    syn:
        slots:
            stem [*]
        feature:
            number = enum(singular, plural)
    sem:
        roles:
            referent [*]
            referent = {$slot.stem}
    phon:
        /{$slot.stem}/
        realization:
            case [syn.number]:
                [plural]:
                    a => e
                base:
"#;

struct Files(PathBuf);
impl Files {
    fn new() -> Self {
        static NEXT: AtomicUsize = AtomicUsize::new(0);
        let path = std::env::temp_dir().join(format!(
            "conlang-preview-{}-{}",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        ));
        std::fs::create_dir_all(&path).unwrap();
        Self(path)
    }
    fn put(&self, name: &str, source: &str) -> String {
        let path = self.0.join(name);
        std::fs::write(&path, source).unwrap();
        path.to_str().unwrap().into()
    }
}
impl Drop for Files {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}
fn run(args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_conlang"))
        .args(args)
        .output()
        .unwrap()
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

#[test]
fn named_type_arguments_work_in_source_and_runtime_cli_references() {
    let files = Files::new();
    let source = include_str!("../../../tutorials/named-type-arguments/phrases.lang");
    let path = files.put("named.lang", source);
    assert!(
        success(run(&["preview", &path, "--sign", "demo", "--trace"])).contains("表層: \"a u b\"")
    );
    for name in [
        "XP<TenseHead, DP, VP>.bar-comp",
        "XP<Spec=DP, Head=TenseHead, Comp=VP>.bar-comp",
    ] {
        assert!(success(run(&[
            "preview",
            &path,
            "--sign",
            name,
            "--slot",
            "head=tense"
        ]))
        .contains("表層: \"u\""));
    }
    files.put(
        "named.lang",
        &source.replace(
            "XP<TenseHead, Comp=VP, Spec=DP>",
            "XP<Head=TenseHead, Comp=VP, Comp=VP>",
        ),
    );
    let output = run(&["preview", &path, "--sign", "demo"]);
    assert!(!output.status.success());
    assert!(output.stdout.is_empty());
    assert!(String::from_utf8_lossy(&output.stderr).contains("TYPE_ARGUMENT_DUPLICATE"));
}

#[test]
fn nested_phrase_tutorial_runs_through_the_shipped_cli() {
    let files = Files::new();
    let source = include_str!("../../../tutorials/nested-types/phrases.lang");
    let path = files.put("phrases.lang", source);
    assert!(
        success(run(&["preview", &path, "--sign", "demo", "--trace"])).contains("表層: \"ba\"")
    );
    assert!(success(run(&[
        "preview",
        &path,
        "--sign",
        "XP<N>.bar-comp",
        "--slot",
        "head=noun"
    ]))
    .contains("表層: \"a\""));
    assert!(!run(&[
        "preview",
        &path,
        "--sign",
        "XP<V>.bar-comp",
        "--slot",
        "head=noun"
    ])
    .status
    .success());
    files.put("phrases.lang", &source.replace("/a/", "/u/"));
    assert!(success(run(&["preview", &path, "--sign", "demo"])).contains("表層: \"bu\""));
}

#[test]
fn sign_instance_type_tutorial_runs_through_the_shipped_cli() {
    let files = Files::new();
    let source = include_str!("../../../tutorials/instance-types/phrases.lang");
    let path = files.put("instances.lang", source);
    assert!(
        success(run(&["preview", &path, "--sign", "demo", "--trace"])).contains("表層: \"a u b\"")
    );
    // DP and a fresh lexical Sign can have identical surface forms; only DP
    // satisfies the specimen slot's nominal type.
    let invalid =
        source.replace("spec: DP()", "spec: twin()") + "\nsign twin:\n    phon:\n        /a/\n";
    files.put("instances.lang", &invalid);
    let output = run(&["preview", &path, "--sign", "demo"]);
    assert!(!output.status.success());
    assert!(output.stdout.is_empty());
    assert!(String::from_utf8_lossy(&output.stderr).contains("DP"));
}

#[test]
fn shared_template_scope_tutorial_runs_through_the_shipped_cli() {
    let files = Files::new();
    let source = include_str!("../../../tutorials/template-scopes/example.lang");
    let path = files.put("scopes.lang", source);
    assert!(success(run(&["preview", &path, "--sign", "NP", "--trace"])).contains("表層: \"a\""));
    assert!(success(run(&["preview", &path, "--sign", "Container"])).contains("表層: \"ba\""));
    assert!(success(run(&[
        "preview",
        &path,
        "--sign",
        "NP.head",
        "--slot",
        "head=noun"
    ]))
    .contains("表層: \"a\""));
    for name in ["NP.private-head", "Container.inner"] {
        let output = run(&["preview", &path, "--sign", name]);
        assert!(!output.status.success());
        assert!(output.stdout.is_empty());
    }
    assert!(
        !run(&["preview", &path, "--sign", "NP.head", "--slot", "head=verb"])
            .status
            .success()
    );
    files.put("scopes.lang", &source.replace("/a/", "/u/"));
    assert!(success(run(&["preview", &path, "--sign", "NP"])).contains("表層: \"u\""));
}

#[test]
fn source_edits_context_and_arbitrary_names_reach_the_engine() {
    let files = Files::new();
    let path = files.put(
        "mine.lang",
        &SOURCE
            .replace("root", "my_word")
            .replace("Form", "MyConstruction"),
    );
    let args = [
        "preview",
        &path,
        "--sign",
        "MyConstruction",
        "--slot",
        "stem=my_word",
        "--context",
        "syn.number=singular",
        "--trace",
    ];
    let singular = success(run(&args));
    assert!(singular.contains("表層: \"a\""));
    assert!(singular.contains("sem.role.referent.sense.core = \"FIRST\""));
    let mut plural_args = args;
    plural_args[7] = "syn.number=plural";
    let plural = success(run(&plural_args));
    assert!(plural.contains("表層: \"e\""), "{plural}");
    assert!(plural.contains("syn.number = \"plural\""));
    assert!(plural.contains("分支 1: 符合"), "{plural}");
    // Same invocation, new source: no cache or fixture supplies the previous /a/.
    files.put(
        "mine.lang",
        &SOURCE
            .replace("root", "my_word")
            .replace("Form", "MyConstruction")
            .replace("/a/", "/e/"),
    );
    assert!(success(run(&args)).contains("表層: \"e\""));
}

#[test]
fn comparison_exposes_meaning_changes_with_identical_surface() {
    let files = Files::new();
    let before = files.put("before.lang", SOURCE);
    let after = files.put("after.lang", &SOURCE.replace("FIRST", "SECOND"));
    let args = [
        "preview",
        &after,
        "--sign",
        "Form",
        "--slot",
        "stem=root",
        "--context",
        "syn.number=singular",
        "--compare",
        &before,
    ];
    let output = success(run(&args));
    assert!(
        output.contains("sem.role.referent.sense.core: \"FIRST\" → \"SECOND\""),
        "{output}"
    );
    assert!(output.contains("表層相同，但內部特徵或語義已改變"));
    assert_eq!(output, success(run(&args)));
    assert_eq!(std::fs::read_to_string(before).unwrap(), SOURCE);
}

#[test]
fn comparison_shows_surface_changes_and_unchanged_scope() {
    let files = Files::new();
    let before = files.put("before.lang", SOURCE);
    let after = files.put("after.lang", &SOURCE.replace("/a/", "/e/"));
    let args = ["preview", &after, "--sign", "root", "--compare", &before];
    assert!(success(run(&args)).contains("surface: \"a\" → \"e\""));
    files.put("after.lang", SOURCE);
    assert!(success(run(&args)).contains("不代表整份語言沒有改變"));
}

#[test]
fn paradigm_autofill_is_selected_by_source_features_and_traced() {
    let files = Files::new();
    let source = r#"Symbol a
Symbol e
Class vowel {a, e}

sign one:
    syn:
        feature:
            number = enum(singular, plural)
            number = singular
    phon:
        /a/

sign many:
    syn:
        feature:
            number = enum(singular, plural)
            number = plural
    phon:
        /e/

paradigm Forms:
    case [syn.number]:
        [singular]: one()
        base: many()

sign Select:
    syn:
        slots:
            item [*]
        map item autofill Forms()
        feature:
            number = enum(singular, plural)
    phon:
        /{$slot.item}/
"#;
    let path = files.put("paradigm.lang", source);
    for (number, surface, member) in [("singular", "a", "one"), ("plural", "e", "many")] {
        let context = format!("syn.number={number}");
        let output = success(run(&[
            "preview",
            &path,
            "--sign",
            "Select",
            "--context",
            &context,
            "--trace",
        ]));
        assert!(output.contains(&format!("表層: {surface:?}")), "{output}");
        assert!(
            output.contains(&format!("Paradigm Forms / 成員 {member}")),
            "{output}"
        );
    }
}

#[test]
fn partial_paradigm_value_calls_reach_real_preview_surfaces() {
    let files = Files::new();
    let path = files.put(
        "past.lang",
        include_str!("../../../tutorials/partial-value-calls/past.lang"),
    );
    for (sign, expected) in [
        ("walked_demo", "walked"),
        ("went_demo", "went"),
        ("sang_demo", "sang"),
    ] {
        let output = success(run(&["preview", &path, "--sign", sign, "--trace"]));
        assert!(output.contains(&format!("表層: {expected:?}")), "{output}");
    }
}

#[test]
fn inspect_reports_partial_base_and_chained_call_member_identity() {
    let files = Files::new();
    let path = files.put(
        "past.lang",
        include_str!("../../../tutorials/partial-value-calls/past.lang"),
    );
    let partial = success(run(&[
        "preview",
        &path,
        "--paradigm",
        "PAST",
        "--inspect",
        "--trace",
    ]));
    assert!(partial.contains("成員: DefaultPast"), "{partial}");
    assert!(partial.contains("剩餘參數: stem"), "{partial}");
    assert!(partial.contains("CASE_UNBOUND_PARAMETER"), "{partial}");
    let full = success(run(&[
        "preview",
        &path,
        "--sign",
        "WALK",
        "--inspect",
        "--application",
        "PAST()(stem: GO())",
    ]));
    assert!(full.contains("成員: WENT"), "{full}");
    assert!(full.contains("飽和: true"), "{full}");
    assert!(!run(&[
        "preview",
        &path,
        "--sign",
        "WALK",
        "--inspect",
        "--application",
        "PAST()(typo: GO())"
    ])
    .status
    .success());
}

#[test]
fn errors_are_failures_not_successful_or_stale_previews() {
    let files = Files::new();
    let path = files.put("mine.lang", SOURCE);
    for tail in [
        vec!["--sign", "missing"],
        vec!["--sign", "Form"],
        vec!["--sign", "Form", "--slot", "stem=missing"],
        vec![
            "--sign",
            "Form",
            "--slot",
            "stem=root",
            "--context",
            "syn.number=invalid",
        ],
        vec!["--sign", "root", "--compare", "does-not-exist.lang"],
        vec![
            "--sign",
            "root",
            "--slot",
            "stem=root",
            "--slot",
            "stem=root",
        ],
        vec!["--sign", "root", "--context", "number=plural"],
        vec!["--sign", "root", "--bogus"],
        vec!["--sign"],
    ] {
        let mut args = vec!["preview", &path];
        args.extend(tail);
        let output = run(&args);
        assert!(!output.status.success(), "{args:?}");
        assert!(output.stdout.is_empty(), "{args:?}");
        assert!(!output.stderr.is_empty());
    }
    files.put(
        "mine.lang",
        "sign broken:\n    syn:\n        feature:\n            !!!",
    );
    let output = run(&["preview", &path, "--sign", "root"]);
    assert!(!output.status.success());
    assert!(String::from_utf8_lossy(&output.stderr).contains("解析失敗"));
}

#[test]
fn authoring_inventory_is_compiled_and_editable() {
    let files = Files::new();
    let path = files.put("inventory.lang", "Symbol a\nSymbol e\nClass vowel {a, e}\n");
    let output = success(run(&["preview", &path, "--inventory"]));
    assert!(output.contains("音段數: 2"));
    assert!(output.contains("Class vowel: a, e"));
    files.put("inventory.lang", "Symbol a\nClass vowel {a}\n");
    assert!(success(run(&["preview", &path, "--inventory"])).contains("音段數: 1"));
    assert!(!run(&["preview", &path, "--inventory", "--sign", "word"])
        .status
        .success());
}

#[test]
fn authoring_project_uses_real_resolver_and_does_not_create_store() {
    let files = Files::new();
    files.put("project.toml", "[packages]\nroots = [\"natural:author@1\"]\n[packages.aliases]\nLocal = \"natural:author\"\n");
    let package = files.0.join("packages/natural/author");
    std::fs::create_dir_all(package.join("code")).unwrap();
    std::fs::write(package.join("package.toml"), "schema = 2\nid = \"natural:author\"\nversion = \"1\"\nlayer = \"overlay\"\ncapabilities = [\"signs\"]\ncode = [\"code/main.lang\"]\n").unwrap();
    let code = "Symbol a\nSymbol e\nClass vowel {a, e}\nsign hidden:\n    phon:\n        /a/\nexport sign word:\n    phon:\n        /a/\n";
    std::fs::write(package.join("code/main.lang"), code).unwrap();
    let path = files.put("own.lang", "");
    let root = files.0.to_str().unwrap();
    assert!(success(run(&[
        "preview",
        &path,
        "--project",
        root,
        "--sign",
        "Local.word"
    ]))
    .contains("表層: \"a\""));
    assert!(!run(&[
        "preview",
        &path,
        "--project",
        root,
        "--sign",
        "Local.hidden"
    ])
    .status
    .success());
    std::fs::write(package.join("code/main.lang"), code.replace("/a/", "/e/")).unwrap();
    assert!(success(run(&[
        "preview",
        &path,
        "--project",
        root,
        "--sign",
        "Local.word"
    ]))
    .contains("表層: \"e\""));
    for name in ["objects", "nodes", "format", "packages.lock.json"] {
        assert!(!files.0.join(name).exists());
    }
    assert!(!run(&[
        "preview",
        &path,
        "--project",
        "missing-authoring-project",
        "--sign",
        "Local.word"
    ])
    .status
    .success());
}

#[test]
fn selection_and_partial_inspection_follow_user_source() {
    let files = Files::new();
    let source = "Symbol a\nClass vowel {a}\nsign atom:\n    phon:\n        /a/\nsign Pair:\n    syn:\n        slots:\n            head [*]\n        feature:\n            number = enum(one, many)\n    phon:\n        /{$slot.head}/\nparadigm Choice:\n    case [syn.number]:\n        [many]: Pair()\n        base: Pair()\n";
    let path = files.put("partial.lang", source);
    let selected = success(run(&[
        "preview",
        &path,
        "--paradigm",
        "Choice",
        "--context",
        "syn.number=many",
        "--trace",
    ]));
    assert!(selected.contains("成員: Pair"));
    assert!(selected.contains("飽和: false"));
    assert!(selected.contains("剩餘參數: head"));
    assert!(!selected.contains("表層:"));
    let filled = success(run(&[
        "preview",
        &path,
        "--paradigm",
        "Choice",
        "--context",
        "syn.number=many",
        "--slot",
        "head=atom",
    ]));
    assert!(filled.contains("飽和: true"));
    assert!(!filled.contains("剩餘參數:"));
    assert!(!run(&[
        "preview",
        &path,
        "--paradigm",
        "Choice",
        "--context",
        "syn.number=invalid"
    ])
    .status
    .success());
    let application = success(run(&[
        "preview",
        &path,
        "--sign",
        "atom",
        "--inspect",
        "--application",
        "Pair(head: atom())",
    ]));
    assert!(application.contains("飽和: true"));
    assert!(application.contains("填入: head = atom"));
    assert!(!run(&[
        "preview",
        &path,
        "--sign",
        "atom",
        "--inspect",
        "--application",
        "Pair(wrong: atom())"
    ])
    .status
    .success());
    assert!(!run(&[
        "preview",
        &path,
        "--sign",
        "atom",
        "--application",
        "Pair(head: atom())"
    ])
    .status
    .success());
    files.put("partial.lang", &source.replace("head", "stem"));
    assert!(
        success(run(&["preview", &path, "--sign", "Pair", "--inspect"])).contains("剩餘參數: stem")
    );
    assert!(!run(&[
        "preview",
        &path,
        "--sign",
        "Pair",
        "--inspect",
        "--slot",
        "head=atom"
    ])
    .status
    .success());
}

#[test]
fn non_error_diagnostics_are_summarized_unless_traced() {
    let files = Files::new();
    let source = include_str!("../../../tutorials/my-language/01-lexicon-and-categories.lang");
    let path = files.put("lexicon.lang", source);
    let quiet = success(run(&["preview", &path, "--sign", "dog"]));
    assert!(!quiet.contains("[Warning BLOCK_EMPTY_WITHOUT_PASS]"), "{quiet}");
    assert!(quiet.contains("目前來源有 "), "{quiet}");
    assert!(quiet.contains("則非錯誤診斷（加 --trace 查看內容）:"), "{quiet}");
    assert!(quiet.contains("  BLOCK_EMPTY_WITHOUT_PASS: "), "{quiet}");
    let traced = success(run(&["preview", &path, "--sign", "dog", "--trace"]));
    assert!(traced.contains("[Warning BLOCK_EMPTY_WITHOUT_PASS]"), "{traced}");
    assert!(!traced.contains("則非錯誤診斷"), "{traced}");
}
