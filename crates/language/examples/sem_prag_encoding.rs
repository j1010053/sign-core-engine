//! Run with: cargo run -p conlang-language --example sem_prag_encoding
//! This JSON is an inspection report, not a new persistence schema.
use conlang_language::construction::{SlotFiller, SlotMap};
use conlang_language::{compile_system, DerivationContext, Dim, Language, SemanticDocumentV1};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let language = Language::parse(include_str!(
        "../../../tutorials/sem-prag-encoding/encoding.lang"
    ))?;
    let system = compile_system(language)?;
    let mut reports = Vec::new();
    for (force, register, polarity) in [
        ("assertion", "neutral", "positive"),
        ("question", "neutral", "positive"),
        ("assertion", "respectful", "positive"),
        ("assertion", "neutral", "negative"),
    ] {
        let result = system.derive_with_context(
            "Give",
            &[
                SlotFiller::sign("subject", "speaker"),
                SlotFiller::sign("object", "book"),
            ],
            &SlotMap::identity(),
            DerivationContext::new()
                .feature(Dim::Sem, "polarity", polarity)
                .feature(Dim::Prag, "force", force)
                .feature(Dim::Prag, "register", register),
        )?;
        reports.push(serde_json::json!({
            "input": { "force": force, "register": register, "polarity": polarity },
            "surface": result.surface,
            "sem": SemanticDocumentV1::from_sem_node(&result.token.sem),
            "prag": result.token.prag.iter().cloned().collect::<std::collections::BTreeMap<_, _>>(),
            "rule_count": result.rules.len(),
        }));
    }
    println!("{}", serde_json::to_string_pretty(&reports)?);
    Ok(())
}
