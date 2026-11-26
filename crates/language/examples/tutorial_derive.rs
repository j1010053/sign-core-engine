//! Run the complete grammar from the synchronic tutorial.
use conlang_language::construction::{SlotFiller, SlotMap};
use conlang_language::{compile_system, DerivationContext, Dim, Language};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let source = include_str!("../tests/fixtures/tutorial_complete.lang");
    let system = compile_system(Language::parse(source)?)?;
    let np = system.derive_with_context(
        "TutorialNP",
        &[SlotFiller::sign("stem", "dog")],
        &SlotMap::identity(),
        DerivationContext::new().feature(Dim::Syn, "number", "plural"),
    )?;
    let clause = system.derive(
        "TutorialClause",
        &[
            SlotFiller::token("subject", &np.token),
            SlotFiller::sign("predicate", "run"),
        ],
        &SlotMap::identity(),
    )?;
    println!("NP: {}", np.surface);
    println!("Clause: {}", clause.surface);
    Ok(())
}
