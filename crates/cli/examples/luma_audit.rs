//! Companion to showcase/luma: inspect validation and round-trip the real source.
use conlang_changeset::evolution::NodeId;
use conlang_language::construction::SlotMap;
use conlang_language::{compile_system, Language, LibrarySpec};
use conlang_persistence::GraphStore;

fn main() {
    std::thread::Builder::new()
        .name("luma-audit".into())
        .stack_size(16 * 1024 * 1024)
        .spawn(audit)
        .expect("start audit")
        .join()
        .expect("audit passed");
}

fn audit() {
    let source = std::fs::read_to_string("showcase/luma/luma.lang").expect("Luma source");
    let language = Language::parse(&source).expect("parse Luma");
    let canonical = language.dump();
    let restored = Language::parse(&canonical).expect("parse canonical Luma");
    assert_eq!(restored.dump(), canonical);
    let original = match compile_system(language) {
        Ok(system) => system,
        Err(conlang_language::system::CompileSystemError::Validation(report)) => {
            for diagnostic in report.diagnostics() {
                if diagnostic.severity == conlang_language::Severity::Error {
                    eprintln!("{}: {}", diagnostic.code, diagnostic.message);
                }
            }
            std::process::exit(1);
        }
        Err(error) => panic!("{error:#?}"),
    };
    let roundtrip = compile_system(restored).expect("compile canonical source");
    for (name, expected) in [
        ("TwoSmallBoats", "ne paluni"),
        ("ChildrenAreSmall", "tamara niki ri"),
        ("VillageReport", "nalo lo ni meli ri loma"),
    ] {
        let before = original
            .derive(name, &[], &SlotMap::identity())
            .expect("derive original");
        let after = roundtrip
            .derive(name, &[], &SlotMap::identity())
            .expect("derive canonical");
        assert_eq!(before.surface, expected);
        assert_eq!(after.surface, before.surface);
        assert_eq!(after.token.sem, before.token.sem);
        assert_eq!(after.token.syn, before.token.syn);
        assert_eq!(after.token.prag, before.token.prag);
    }
    let report: serde_json::Value = serde_json::from_str(
        &std::fs::read_to_string("showcase/luma/build/verification.json")
            .expect("CLI verification"),
    )
    .expect("verification JSON");
    assert_eq!(
        conlang_language::sha256_hex(source.as_bytes()),
        report["source_sha256"].as_str().unwrap()
    );
    let project =
        std::path::Path::new("showcase/luma").join(report["history"]["project"].as_str().unwrap());
    let graph = GraphStore::open(&project)
        .expect("open project")
        .load(LibrarySpec::default())
        .expect("load and verify project");
    graph.verify_all().expect("replay every history edge");
    assert_eq!(graph.len(), 4);
    let root_id = NodeId::parse(report["history"]["nodes"]["ancestral"].as_str().unwrap()).unwrap();
    let root = graph.snapshot(&root_id).unwrap();
    for (stage, expected) in [
        ("ancestral", "palu"),
        ("coastal", "halu"),
        ("modern", "salu"),
        ("upland", "paru"),
    ] {
        let id = NodeId::parse(report["history"]["nodes"][stage].as_str().unwrap()).unwrap();
        let snapshot = graph.snapshot(&id).unwrap();
        for sign in &root.language().signs {
            assert_eq!(
                snapshot.language().sign_named(&sign.name).unwrap().id,
                sign.id,
                "stored identity must survive sound change: {}",
                sign.name
            );
        }
        let system =
            compile_system(snapshot.language().clone()).expect("compile historical snapshot");
        let result = system
            .derive("boat", &[], &SlotMap::identity())
            .expect("derive historical boat");
        assert_eq!(result.surface, expected);
        assert_eq!(
            result.token.construction_id,
            root.language().sign_named("boat").unwrap().id
        );
        assert_eq!(result.token.sem.field("gloss"), Some("BOAT"));
    }
    let audit = serde_json::json!({
        "status": "passed", "source_sha256": report["source_sha256"],
        "project": report["history"]["project"], "canonical_nested_derivations": 3,
        "history_nodes_replayed": 4, "stored_sign_identities_preserved_per_node": root.language().signs.len(),
        "boat_identity_and_meaning_preserved": true,
    });
    std::fs::write(
        "showcase/luma/build/semantic-audit.json",
        serde_json::to_string_pretty(&audit).unwrap(),
    )
    .unwrap();
    println!("Luma: 3 canonical derivations, 4 replayed nodes, stable Sign identities and meaning passed.");
}
