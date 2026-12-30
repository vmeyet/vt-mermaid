//! Agreement with mermaid itself on every corpus ER diagram, from the oracle's committed results: level A (accepts and
//! refuses the same sources) and level B (the same entities, attributes, relationships, subgraphs and styles).

use serde_json::Value;

use super::db::ErDiagram;
use super::lexer::Cardinality;
use super::{Limits, read};
use crate::agreement::{assert_agrees, defined, given, sanitized, style_classes, text};

/// Mermaid has no limit of its own on an ER diagram.
const MERMAID: Limits = Limits { nodes: usize::MAX, edges: usize::MAX };

#[test]
fn the_parser_agrees_with_mermaid_on_the_corpus() {
    assert_agrees("er", |prepared| read(prepared, MERMAID), meaning_of, comparable);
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
        let (name, id, alias) = (text(&entity["name"]), text(&entity["id"]), text(&entity["alias"]));
        format!("entity {name:?} {id:?} {alias:?} {attributes:?} {}", given(entity))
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
        let (id, title, direction) = (text(&subgraph["id"]), text(&subgraph["title"]), text(&subgraph["dir"]));
        format!("subgraph {id:?} {title:?} {nodes:?} {direction} {}", given(subgraph))
    }));
    lines.extend(style_classes(&meaning["styleClasses"]));
    lines
}

fn meaning_of(diagram: &ErDiagram) -> Vec<String> {
    let mut lines = vec![format!("direction {:?}", diagram.direction)];
    lines.extend(diagram.entities.iter().map(|entity| {
        let attributes: Vec<String> = entity
            .attributes
            .iter()
            .map(|attribute| {
                let keys: Vec<String> = attribute.keys.iter().map(|key| sanitized(key)).collect();
                format!("{:?} {:?} {keys:?} {:?}", sanitized(&attribute.kind), sanitized(&attribute.name), sanitized(&attribute.comment))
            })
            .collect();
        let (name, id, alias) = (sanitized(&entity.name), sanitized(&entity.id), sanitized(&entity.alias));
        format!("entity {name:?} {id:?} {alias:?} {attributes:?} {:?}", entity.styling)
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
        format!(
            "subgraph {:?} {:?} {nodes:?} {} {:?}",
            sanitized(&subgraph.id),
            sanitized(&subgraph.title),
            subgraph.direction.map_or_else(|| "-".to_owned(), |direction| format!("{direction:?}")),
            subgraph.styling
        )
    }));
    lines.extend(defined(&diagram.classes));
    lines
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
