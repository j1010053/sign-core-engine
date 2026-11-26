//! The executable companion to `tutorials/共時lang語法教學_v1.md`.
//!
//! Usage: `cargo run -p conlang-language --example tutorial_course -- my-language.lang form cat plural`
//! The target and optional operands select a checkpoint observation, not a different program.

use conlang_language::construction::{SlotFiller, SlotMap};
use conlang_language::{compile_system, DerivationContext, Dim, Language, SystemDerivation};

fn print_result(result: &SystemDerivation) {
    println!("surface: {}", result.surface);
    println!("syn: {:?}", result.token.syn);
    println!("roles: {:?}", result.token.sem.roles);
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut args = std::env::args().skip(1);
    let path = args.next().ok_or("need a .lang path")?;
    let target = args
        .next()
        .ok_or("need a target: word|noun|pair|np|form|copula|clause|when|partial")?;
    let operands = args.collect::<Vec<_>>();
    let source = std::fs::read_to_string(path)?;
    let system = compile_system(Language::parse(&source)?)?;
    let result = match target.as_str() {
        "word" if operands.len() <= 1 => {
            let item = operands.first().map(String::as_str).unwrap_or("dog");
            system.derive(
                "Word",
                &[SlotFiller::sign("item", item)],
                &SlotMap::identity(),
            )?
        }
        "noun" if operands.len() <= 1 => {
            let item = operands.first().map(String::as_str).unwrap_or("cat");
            system.derive(
                "NounWord",
                &[SlotFiller::sign("item", item)],
                &SlotMap::identity(),
            )?
        }
        "pair" if operands.len() <= 2 => {
            let first = operands.first().map(String::as_str).unwrap_or("dog");
            let second = operands.get(1).map(String::as_str).unwrap_or("cat");
            system.derive(
                "Pair",
                &[
                    SlotFiller::sign("first", first),
                    SlotFiller::sign("second", second),
                ],
                &SlotMap::identity(),
            )?
        }
        "np" if operands.len() <= 1 => {
            let head = operands.first().map(String::as_str).unwrap_or("cat");
            system.derive(
                "NounPhrase",
                &[SlotFiller::sign("head", head)],
                &SlotMap::identity(),
            )?
        }
        "form" if operands.len() <= 2 => {
            let head = operands.first().map(String::as_str).unwrap_or("cat");
            let number = operands.get(1).map(String::as_str).unwrap_or("plural");
            if !matches!(number, "singular" | "plural") {
                return Err("form number must be singular or plural".into());
            }
            system.derive_with_context(
                "InflectedNounPhrase",
                &[SlotFiller::sign("head", head)],
                &SlotMap::identity(),
                DerivationContext::new().feature(Dim::Syn, "number", number),
            )?
        }
        "copula" if operands.len() <= 1 => {
            let subject = operands.first().map(String::as_str).unwrap_or("first");
            if subject == "first" {
                system.derive(
                    "CopularClause",
                    &[SlotFiller::sign("subject", "CourseFirstSubject")],
                    &SlotMap::identity(),
                )?
            } else {
                let number = if subject == "cat" {
                    "plural"
                } else {
                    "singular"
                };
                let phrase = system.derive_with_context(
                    "InflectedNounPhrase",
                    &[SlotFiller::sign("head", subject)],
                    &SlotMap::identity(),
                    DerivationContext::new().feature(Dim::Syn, "number", number),
                )?;
                system.derive(
                    "CopularClause",
                    &[SlotFiller::token("subject", &phrase.token)],
                    &SlotMap::identity(),
                )?
            }
        }
        "clause" => {
            if operands.len() > 1 {
                return Err("clause accepts at most one head sign (dog or cat)".into());
            }
            let head = operands.first().map(String::as_str).unwrap_or("dog");
            let number = if head == "cat" { "plural" } else { "singular" };
            let subject = system.derive_with_context(
                "InflectedNounPhrase",
                &[SlotFiller::sign("head", head)],
                &SlotMap::identity(),
                DerivationContext::new().feature(Dim::Syn, "number", number),
            )?;
            system.derive(
                "Clause",
                &[
                    SlotFiller::token("subject", &subject.token),
                    SlotFiller::sign("predicate", "run"),
                ],
                &SlotMap::identity(),
            )?
        }
        "when" if operands.len() <= 1 => {
            let input = operands.first().map(String::as_str).unwrap_or("dog");
            system.derive(
                "CourseWhen",
                &[SlotFiller::sign("input", input)],
                &SlotMap::identity(),
            )?
        }
        "partial" if operands.len() <= 1 => {
            let variant = operands.first().map(String::as_str).unwrap_or("left");
            if !matches!(variant, "left" | "right") {
                return Err("partial variant must be left or right".into());
            }
            let selected = system
                .evaluate_paradigm(
                    "CourseForm",
                    &DerivationContext::new().feature(Dim::Syn, "variant", variant),
                )?
                .value;
            println!("selected: {:?}", selected.sign_id());
            println!(
                "residual: {:?}",
                selected
                    .residual_parameters()
                    .iter()
                    .map(|parameter| parameter.name.as_str())
                    .collect::<Vec<_>>()
            );
            let completed =
                system.apply_arguments(&selected, &[SlotFiller::sign("value", "CourseAtom")])?;
            println!(
                "residual after apply: {:?}",
                completed.residual_parameters()
            );
            let output = system.derive(
                "CourseOutput",
                &[SlotFiller::token("item", completed.token().unwrap())],
                &SlotMap::identity(),
            )?;
            print_result(&output);
            return Ok(());
        }
        _ => return Err(
                "invalid target or too many operands; use word|noun|pair|np|form|copula|clause|when|partial"
                .into(),
        ),
    };
    print_result(&result);
    Ok(())
}
