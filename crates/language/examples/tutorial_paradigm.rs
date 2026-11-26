//! Run with `cargo run --release -p conlang-language --example tutorial_paradigm`.
//! Windows debug derivation currently exceeds the main-thread stack.
use conlang_language::construction::{SlotFiller, SlotMap};
use conlang_language::{compile_system, DerivationContext, Dim, Language};

fn source<'a>(document: &'a str, tag: &str) -> Result<&'a str, Box<dyn std::error::Error>> {
    let marker = format!("<!-- conlang-test: {tag} -->");
    Ok(document
        .split_once(&marker)
        .ok_or("missing example marker")?
        .1
        .split_once("```lang\n")
        .ok_or("missing lang block")?
        .1
        .split_once("\n```")
        .ok_or("missing closing fence")?
        .0)
}

fn show_be() -> Result<(), Box<dyn std::error::Error>> {
    let main = include_str!("../../../tutorials/共時lang語法教學_v1.md").replace("\r\n", "\n");
    let be = compile_system(Language::parse(source(
        &main,
        "paradigm-deferred-autofill",
    )?)?)?;
    for (tense, person, number) in [
        ("present", "first", "singular"),
        ("present", "third", "singular"),
        ("present", "third", "plural"),
        ("past", "third", "singular"),
    ] {
        let context = DerivationContext::new()
            .feature(Dim::Syn, "tense", tense)
            .feature(Dim::Syn, "person", person)
            .feature(Dim::Syn, "number", number);
        let selected = be.evaluate_paradigm("TutorialBE", &context)?;
        let member = be
            .effective_language()
            .signs
            .iter()
            .find(|sign| &sign.id == selected.value.sign_id())
            .ok_or("missing member")?;
        println!("BE {tense}/{person}/{number}: {}", member.name);
    }
    let subject = SlotFiller::sign("subject", "TutorialThirdSubject");
    println!(
        "Autofill: {}",
        be.derive("TutorialCopularClause", &[subject], &SlotMap::identity())?
            .surface
    );
    println!(
        "Explicit: {}",
        be.derive(
            "TutorialCopularClause",
            &[subject, SlotFiller::sign("copula", "be")],
            &SlotMap::identity()
        )?
        .surface
    );

    Ok(())
}

fn show_form() -> Result<(), Box<dyn std::error::Error>> {
    let chapter =
        include_str!("../../../tutorials/Paradigm與SignApplication教學.md").replace("\r\n", "\n");
    let system = compile_system(Language::parse(source(
        &chapter,
        "paradigm-parameterized",
    )?)?)?;
    for variant in ["left", "right"] {
        let context = DerivationContext::new().feature(Dim::Syn, "variant", variant);
        let result = system.derive_with_context(
            "chooser",
            &[SlotFiller::sign("value", "atom")],
            &SlotMap::identity(),
            context,
        )?;
        println!("FORM {variant}: {}", result.surface);
    }
    let selected = system
        .evaluate_paradigm(
            "FORM",
            &DerivationContext::new().feature(Dim::Syn, "variant", "left"),
        )?
        .value;
    println!(
        "Partial parameters: {}",
        selected.residual_parameters().len()
    );
    let completed = system.apply_arguments(&selected, &[SlotFiller::sign("value", "atom")])?;
    let token = completed.token().ok_or("expected applied Sign")?;
    let result = system.derive(
        "output",
        &[SlotFiller::token("item", token)],
        &SlotMap::identity(),
    )?;
    println!("Completed: {}", result.surface);
    Ok(())
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    show_be()?;
    show_form()
}
