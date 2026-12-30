//! Agreement with mermaid itself on every corpus ER diagram, from the oracle's committed results: level A (accepts and
//! refuses the same sources) and level B (the same entities, attributes, relationships and subgraphs).

use serde_json::Value;

use super::db::ErDiagram;
use super::lexer::{Cardinality, Direction};
use super::{Limits, parse};
use crate::agreement::{assert_agrees, sanitized, text};

/// Mermaid has no limit of its own on an ER diagram.
const MERMAID: Limits = Limits { bytes: usize::MAX, nodes: usize::MAX, edges: usize::MAX };

#[test]
fn the_parser_agrees_with_mermaid_on_the_corpus() {
    assert_agrees("er", |source| parse(source, MERMAID), meaning_of, comparable);
}

/// The oracle's meaning, each part one line, texts made comparable.
fn comparable(meaning: &Value) -> Vec<String> {
    let mut lines = vec![format!("direction {}", text(&meaning["direction"]))];
    lines.extend(meaning["entities"].as_array().unwrap().iter().map(|entity| {
        let attributes: Vec<String> = entity["attributes"]
            .as_array()
            .unwrap()
            .iter()
            .map(|attribute| {
                let keys: Vec<String> = attribute["keys"].as_array().unwrap().iter().map(text).collect();
                format!("{:?} {:?} {keys:?} {:?}", text(&attribute["type"]), text(&attribute["name"]), text(&attribute["comment"]))
            })
            .collect();
        format!("entity {:?} {:?} {:?} {attributes:?}", text(&entity["name"]), text(&entity["id"]), text(&entity["alias"]))
    }));
    lines.extend(meaning["relationships"].as_array().unwrap().iter().map(|relationship| {
        format!(
            "relationship {:?} {:?} {:?} {} {} {}",
            text(&relationship["entityA"]),
            text(&relationship["entityB"]),
            text(&relationship["roleA"]),
            text(&relationship["cardA"]),
            text(&relationship["cardB"]),
            text(&relationship["relType"])
        )
    }));
    lines.extend(meaning["subgraphs"].as_array().unwrap().iter().map(|subgraph| {
        let nodes: Vec<String> = subgraph["nodes"].as_array().unwrap().iter().map(text).collect();
        format!("subgraph {:?} {:?} {nodes:?} {}", text(&subgraph["id"]), text(&subgraph["title"]), text(&subgraph["dir"]))
    }));
    lines
}

fn meaning_of(diagram: &ErDiagram) -> Vec<String> {
    let mut lines = vec![format!("direction {}", direction(Some(diagram.direction)))];
    lines.extend(diagram.entities.iter().map(|entity| {
        let attributes: Vec<String> = entity
            .attributes
            .iter()
            .map(|attribute| {
                let keys: Vec<String> = attribute.keys.iter().map(|key| sanitized(key)).collect();
                format!("{:?} {:?} {keys:?} {:?}", sanitized(&attribute.kind), sanitized(&attribute.name), sanitized(&attribute.comment))
            })
            .collect();
        format!("entity {:?} {:?} {:?} {attributes:?}", sanitized(&entity.name), sanitized(&entity.id), sanitized(&entity.alias))
    }));
    lines.extend(diagram.relationships.iter().map(|relationship| {
        format!(
            "relationship {:?} {:?} {:?} {} {} {}",
            sanitized(&relationship.from),
            sanitized(&relationship.to),
            sanitized(&relationship.role),
            cardinality(relationship.to_cardinality),
            cardinality(relationship.from_cardinality),
            if relationship.identifying { "IDENTIFYING" } else { "NON_IDENTIFYING" }
        )
    }));
    lines.extend(diagram.subgraphs.iter().map(|subgraph| {
        let nodes: Vec<String> = subgraph.nodes.iter().map(|node| sanitized(node)).collect();
        format!("subgraph {:?} {:?} {nodes:?} {}", sanitized(&subgraph.id), sanitized(&subgraph.title), direction(subgraph.direction))
    }));
    lines
}

fn direction(direction: Option<Direction>) -> &'static str {
    match direction {
        None => "-",
        Some(Direction::TB) => "TB",
        Some(Direction::BT) => "BT",
        Some(Direction::RL) => "RL",
        Some(Direction::LR) => "LR",
    }
}

fn cardinality(cardinality: Cardinality) -> &'static str {
    match cardinality {
        Cardinality::ZeroOrOne => "ZERO_OR_ONE",
        Cardinality::ZeroOrMore => "ZERO_OR_MORE",
        Cardinality::OneOrMore => "ONE_OR_MORE",
        Cardinality::OnlyOne => "ONLY_ONE",
        Cardinality::MdParent => "MD_PARENT",
    }
}
