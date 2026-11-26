//! Real-executable checks: enable one module with CONLANG_LOG; stdout stays stable.
use std::path::PathBuf;
use std::process::{Command, Output};
use std::sync::atomic::{AtomicUsize, Ordering};

struct Source(PathBuf);

impl Source {
    fn new() -> Self {
        static NEXT: AtomicUsize = AtomicUsize::new(0);
        let path = std::env::temp_dir().join(format!(
            "conlang-log-{}-{}.lang",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        ));
        std::fs::write(
            &path,
            "Symbol a\nClass vowel {a}\n\nsign word:\n    phon:\n        /a/\n",
        )
        .unwrap();
        Self(path)
    }

    fn run(&self, filter: Option<&str>, sign: &str) -> Output {
        let mut command = Command::new(env!("CARGO_BIN_EXE_conlang"));
        command.env_remove("CONLANG_LOG");
        if let Some(filter) = filter {
            command.env("CONLANG_LOG", filter);
        }
        command.args([
            "preview",
            self.0.to_str().unwrap(),
            "--sign",
            sign,
            "--trace",
        ]);
        command.output().unwrap()
    }
}

impl Drop for Source {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(&self.0);
    }
}

fn events(output: &Output) -> Vec<serde_json::Value> {
    String::from_utf8_lossy(&output.stderr)
        .lines()
        .filter_map(|line| serde_json::from_str(line).ok())
        .collect()
}

#[test]
fn disabled_or_invalid_logging_preserves_all_output_and_exit_status() {
    let source = Source::new();
    for sign in ["word", "missing"] {
        let baseline = source.run(None, sign);
        for filter in ["", "off", "language=not_a_level"] {
            let actual = source.run(Some(filter), sign);
            assert_eq!(actual.status.code(), baseline.status.code());
            assert_eq!(actual.stdout, baseline.stdout);
            assert_eq!(actual.stderr, baseline.stderr);
        }
    }
}

#[test]
fn selected_module_logs_do_not_change_derivation_or_input() {
    let source = Source::new();
    let before = std::fs::read(&source.0).unwrap();
    let baseline = source.run(None, "word");
    assert!(baseline.status.success());
    let actual = source.run(Some("app::preview=debug"), "word");
    assert_eq!(actual.stdout, baseline.stdout);
    assert_eq!(actual.status.code(), baseline.status.code());
    let events = events(&actual);
    assert!(events.iter().any(|event| event["target"] == "app::preview"));
    assert!(events.iter().all(|event| matches!(
        event["target"].as_str(),
        Some("app::preview" | "conlang_request")
    )));
    assert_eq!(std::fs::read(&source.0).unwrap(), before);
}

#[test]
fn actual_service_error_has_correlation_and_keeps_the_original_error_text() {
    let source = Source::new();
    let baseline = source.run(None, "missing");
    let actual = source.run(Some("app::preview=debug,language::system=debug"), "missing");
    assert!(!actual.status.success());
    assert_eq!(actual.status.code(), baseline.status.code());
    assert_eq!(actual.stdout, baseline.stdout);
    let original_lines: String = String::from_utf8_lossy(&actual.stderr)
        .split_inclusive('\n')
        .filter(|line| {
            serde_json::from_str::<serde_json::Value>(line)
                .map_or(true, |event| !event["target"].is_string())
        })
        .collect();
    assert_eq!(original_lines.as_bytes(), baseline.stderr);
    let events = events(&actual);
    let errors: Vec<_> = events
        .iter()
        .filter(|event| event["level"] == "ERROR")
        .collect();
    assert!(!errors.is_empty());
    let ids: Vec<_> = errors
        .iter()
        .map(|event| {
            event["spans"]
                .as_array()
                .unwrap()
                .iter()
                .find_map(|span| span["trace_id"].as_str())
                .unwrap()
        })
        .collect();
    assert!(ids.iter().all(|id| id == &ids[0]));
}

struct ProjectFixture(PathBuf);

impl ProjectFixture {
    fn new(label: &str) -> Self {
        let root = std::env::temp_dir().join(format!(
            "conlang-log-project-{}-{label}",
            std::process::id()
        ));
        // Fail on a pre-existing directory; Drop only removes a directory we own.
        std::fs::create_dir(&root).unwrap();
        let fixture = Self(root);
        std::fs::write(fixture.0.join("source.lang"), "Symbol k\nSymbol a\nSymbol t\nSymbol u\nClass consonant {k, t}\nClass vowel {a, u}\n\nglobal trait Core:\n\nsign dog:\n    belongs Noun\n    phon:\n        /tuk/\n    sem:\n        senses:\n            core = DOG\n").unwrap();
        std::fs::write(
            fixture.0.join("weights.tsv"),
            "segment\tweight\nk\t0.25\na\t0.25\nt\t0.25\nu\t0.25\n",
        )
        .unwrap();
        let initialized = fixture.run(
            "init",
            &["--from", fixture.0.join("source.lang").to_str().unwrap()],
            None,
        );
        assert!(initialized.status.success(), "{initialized:?}");
        fixture
    }

    fn run(&self, command: &str, args: &[&str], filter: Option<&str>) -> Output {
        let mut process = Command::new(env!("CARGO_BIN_EXE_conlang"));
        process.env_remove("CONLANG_LOG");
        if let Some(filter) = filter {
            process.env("CONLANG_LOG", filter);
        }
        process
            .arg(command)
            .arg(self.0.join("project"))
            .args(args)
            .output()
            .unwrap()
    }

    fn files(&self) -> std::collections::BTreeMap<PathBuf, Vec<u8>> {
        fn collect(
            root: &std::path::Path,
            dir: &std::path::Path,
            files: &mut std::collections::BTreeMap<PathBuf, Vec<u8>>,
        ) {
            for entry in std::fs::read_dir(dir).unwrap() {
                let path = entry.unwrap().path();
                if path.is_dir() {
                    collect(root, &path, files);
                } else {
                    files.insert(
                        path.strip_prefix(root).unwrap().to_owned(),
                        std::fs::read(path).unwrap(),
                    );
                }
            }
        }
        let root = self.0.join("project");
        let mut files = std::collections::BTreeMap::new();
        collect(&root, &root, &mut files);
        files
    }
}

impl Drop for ProjectFixture {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

#[test]
fn real_cli_query_generation_and_commit_preserve_output_and_saved_bytes_with_logging() {
    // Run the executable, not just run() on a Rust test thread: Windows' main
    // stack is smaller by default. This catches both stack and logging regressions.
    let baseline = ProjectFixture::new("baseline");
    let traced = ProjectFixture::new("traced");
    let baseline_weights = baseline.0.join("weights.tsv");
    let commands = [
        ("lexicon", vec![]),
        (
            "propose",
            vec![
                "--name",
                "new",
                "--gloss",
                "TEST",
                "--weights",
                baseline_weights.to_str().unwrap(),
                "--count",
                "3",
            ],
        ),
        ("evolve", vec!["--rule", "t => k"]),
        ("lexicon", vec![]),
    ];
    for (command, args) in commands {
        let expected = baseline.run(command, &args, None);
        let actual = traced.run(
            command,
            &args,
            Some("query=debug,generate=debug,changeset=debug,persistence=debug"),
        );
        assert!(expected.status.success(), "{command}: {expected:?}");
        assert!(actual.status.success(), "{command}: {actual:?}");
        assert_eq!(actual.stdout, expected.stdout, "{command}");
        assert!(expected.stderr.is_empty());
        let events = events(&actual);
        assert!(!events.is_empty(), "{command}");
        assert!(events
            .iter()
            .all(|event| event["span"]["trace_id"].is_string()
                || event["spans"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .any(|span| span["trace_id"].is_string())));
        assert_eq!(traced.files(), baseline.files(), "{command}");
    }
}
