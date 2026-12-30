//! Agreement with mermaid itself on every corpus requirement diagram, from the oracle's committed results: level A
//! (accepts and refuses the same sources) and level B (the same direction, requirements, elements and relations).

use serde_json::Value;

use super::db::RequirementDiagram;
use super::lexer::{Direction, RiskLevel, VerifyType};
use super::{Limits, parse};
use crate::agreement::{assert_agrees, sanitized};

/// Mermaid has no limit of its own on a requirement diagram.
const MERMAID: Limits = Limits { bytes: usize::MAX, nodes: usize::MAX, edges: usize::MAX };

#[test]
fn the_parser_agrees_with_mermaid_on_the_corpus() {
    assert_agrees("requirement", |source| parse(source, MERMAID), meaning_of, comparable);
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
