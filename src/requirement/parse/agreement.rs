//! Agreement with mermaid itself on every corpus requirement diagram, from the oracle's committed results: level A
//! (accepts and refuses the same sources) and level B (the same direction, requirements, elements and relations).
//!
//! `cargo test --lib requirement::parse::agreement -- --nocapture` prints the scores and every disagreement.

use std::fs;
use std::path::Path;

use serde_json::Value;

use super::db::RequirementDiagram;
use super::lexer::{Direction, RiskLevel, VerifyType};
use super::{Limits, parse};
use crate::source::sanitized;

/// Mermaid has no limit of its own on a requirement diagram.
const MERMAID: Limits = Limits { bytes: usize::MAX, nodes: usize::MAX, edges: usize::MAX };

#[derive(Debug)]
struct Scores {
    cases: usize,
    level_a: usize,
    compared: usize,
    level_b: usize,
    disagreements: Vec<String>,
}

/// Every case agrees today; a change that breaks one lists it.
#[test]
fn the_parser_agrees_with_mermaid_on_the_corpus() {
    let scores = scores();

    println!("level A: {}/{} cases", scores.level_a, scores.cases);
    println!("level B: {}/{} cases both accept", scores.level_b, scores.compared);
    assert!(scores.disagreements.is_empty(), "{}", scores.disagreements.join("\n"));
}

fn scores() -> Scores {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let verdicts = json(&root.join("oracle/results/parse.json"));
    let meanings = json(&root.join("oracle/results/requirement.json"));
    let mut scores = Scores { cases: 0, level_a: 0, compared: 0, level_b: 0, disagreements: Vec::new() };
    for (path, verdict) in verdicts["cases"].as_object().unwrap().iter().filter(|(path, _)| path.starts_with("requirement/")) {
        let source = fs::read_to_string(root.join("corpus").join(path)).unwrap();
        let parsed = parse(&source, MERMAID);
        let mermaid_accepts = verdict["accepted"].as_bool().unwrap();
        scores.cases += 1;
        if mermaid_accepts == parsed.is_ok() {
            scores.level_a += 1;
        } else {
            scores.disagreements.push(format!(
                "A {path}: mermaid {}, here {:?}",
                if mermaid_accepts { "accepts" } else { "refuses" },
                parsed.as_ref().err()
            ));
        }
        if let (Some(meaning), Ok(diagram)) = (meanings["cases"].get(path), &parsed) {
            scores.compared += 1;
            let (ours, theirs) = (meaning_of(diagram), comparable(meaning));
            if ours == theirs {
                scores.level_b += 1;
            } else {
                scores.disagreements.push(format!("B {path}:\n  mermaid {theirs:?}\n  here    {ours:?}"));
            }
        }
    }
    scores
}

fn json(path: &Path) -> Value {
    serde_json::from_str(&fs::read_to_string(path).unwrap()).unwrap()
}

/// The oracle's meaning, each part one line, texts made comparable.
fn comparable(meaning: &Value) -> Vec<String> {
    let text = |value: &Value| sanitized(value.as_str().unwrap());
    let line = |part: &str, block: &Value, fields: &[&str]| {
        let texts: Vec<String> = fields.iter().map(|&field| text(&block[field])).collect();
        format!("{part} {texts:?}")
    };
    let lines = |part: &'static str, blocks: &Value, fields: &'static [&'static str]| {
        blocks.as_array().unwrap().iter().map(|block| line(part, block, fields)).collect::<Vec<_>>()
    };
    [
        vec![line("diagram", meaning, &["direction"])],
        lines("requirement", &meaning["requirements"], &["name", "type", "id", "text", "risk", "verifyMethod"]),
        lines("element", &meaning["elements"], &["name", "type", "docRef"]),
        lines("relation", &meaning["relations"], &["type", "src", "dst"]),
    ]
    .concat()
}

fn meaning_of(diagram: &RequirementDiagram) -> Vec<String> {
    let direction = match diagram.direction {
        Direction::TB => "TB",
        Direction::BT => "BT",
        Direction::RL => "RL",
        Direction::LR => "LR",
    };
    let line = |part: &str, texts: &[&str]| format!("{part} {:?}", texts.iter().map(|text| sanitized(text)).collect::<Vec<_>>());
    let given = |field: &'_ Option<String>| field.clone().unwrap_or_default();
    let requirements = diagram.requirements.iter().map(|requirement| {
        let risk = requirement.risk.map_or("", RiskLevel::name);
        let verify_method = requirement.verify_method.map_or("", VerifyType::name);
        let (id, text) = (given(&requirement.id), given(&requirement.text));
        line("requirement", &[&requirement.name, requirement.requirement_type.name(), &id, &text, risk, verify_method])
    });
    let elements =
        diagram.elements.iter().map(|element| line("element", &[&element.name, &given(&element.element_type), &given(&element.doc_ref)]));
    let relations =
        diagram.relations.iter().map(|relation| line("relation", &[relation.relation_type.name(), &relation.from, &relation.to]));
    std::iter::once(line("diagram", &[direction])).chain(requirements).chain(elements).chain(relations).collect()
}
