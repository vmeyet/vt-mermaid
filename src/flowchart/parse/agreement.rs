//! Agreement with mermaid itself on every corpus flowchart, from the oracle's committed results: level A (accepts and
//! refuses the same sources) and level B (the same nodes, edges, labels, subgraphs and styles).

use serde_json::Value;

use super::db::TextKind;
use super::{Flowchart, Limits, parse, read};
use crate::agreement::{assert_agrees, defined, given, sanitized, style_classes};
use crate::error::Error;
use crate::style::Styling;

/// Mermaid's own limit, `maxEdges`, and no other, so the corpus is read as mermaid reads it.
const MERMAID: Limits = Limits { nodes: usize::MAX, edges: 500 };

#[test]
fn the_parser_agrees_with_mermaid_on_the_corpus() {
    assert_agrees("flowchart", |prepared| read(prepared, MERMAID), meaning_of, comparable);
}

/// The parts of the oracle's meaning the parser keeps, each part one line, texts made comparable.
fn comparable(meaning: &Value) -> Vec<String> {
    let text = |value: &Value| value.as_str().map_or_else(|| value.to_string(), sanitized);
    let mut lines = vec![format!("direction {}", meaning["direction"].as_str().unwrap_or_default())];
    lines.extend(meaning["nodes"].as_array().unwrap().iter().map(|node| {
        format!(
            "node {} {:?} {} {} {}",
            node["id"].as_str().unwrap(),
            text(&node["text"]),
            node["shape"].as_str().unwrap_or("-"),
            node["labelType"].as_str().unwrap(),
            given(node)
        )
    }));
    lines.extend(meaning["edges"].as_array().unwrap().iter().map(|edge| {
        format!(
            "edge {} {} {} {} {} {:?} {}",
            edge["start"].as_str().unwrap(),
            edge["end"].as_str().unwrap(),
            edge["type"].as_str().unwrap(),
            edge["stroke"].as_str().unwrap(),
            edge["length"].as_u64().map_or_else(|| "-".to_owned(), |length| length.to_string()),
            text(&edge["text"]),
            edge["labelType"].as_str().unwrap()
        )
    }));
    lines.extend(meaning["subgraphs"].as_array().unwrap().iter().map(|subgraph| {
        let nodes: Vec<&str> = subgraph["nodes"].as_array().unwrap().iter().map(|node| node.as_str().unwrap()).collect();
        format!(
            "subgraph {} {:?} {nodes:?} {} {:?}",
            subgraph["id"].as_str().unwrap(),
            text(&subgraph["title"]),
            subgraph["dir"].as_str().unwrap_or("-"),
            subgraph["given"].as_array().unwrap().iter().map(|class| class.as_str().unwrap()).collect::<Vec<_>>()
        )
    }));
    lines.extend(style_classes(&meaning["styleClasses"]));
    lines
}

fn meaning_of(flowchart: &Flowchart) -> Vec<String> {
    let mut lines = vec![format!("direction {:?}", flowchart.direction)];
    lines.extend(flowchart.nodes.iter().map(|node| {
        format!(
            "node {} {:?} {} {} {:?}",
            node.id,
            sanitized(&node.text.value),
            node.shape.as_deref().unwrap_or("-"),
            kind_name(node.text.kind),
            Styling { classes: node.classes.clone(), own: node.own }
        )
    }));
    lines.extend(flowchart.edges.iter().map(|edge| {
        format!(
            "edge {} {} {} {} {} {:?} {}",
            edge.start,
            edge.end,
            edge.link.arrow.name(),
            edge.link.stroke.name(),
            edge.link.length.map_or_else(|| "-".to_owned(), |length| length.to_string()),
            sanitized(&edge.text.value),
            kind_name(edge.text.kind)
        )
    }));
    lines.extend(flowchart.subgraphs.iter().map(|subgraph| {
        let direction = subgraph.direction.map_or_else(|| "-".to_owned(), |direction| format!("{direction:?}"));
        let title = sanitized(&subgraph.title.value);
        format!("subgraph {} {title:?} {:?} {direction} {:?}", subgraph.id, subgraph.nodes, subgraph.classes)
    }));
    lines.extend(defined(&flowchart.classes));
    lines
}

fn kind_name(kind: TextKind) -> &'static str {
    match kind {
        TextKind::Text => "text",
        TextKind::String => "string",
        TextKind::Markdown => "markdown",
    }
}

#[test]
fn a_source_over_the_edge_limit_is_refused_as_mermaid_refuses_it() {
    let source = format!("graph TD\n{}", "A --> B\n".repeat(501));

    assert!(matches!(parse(&source, MERMAID), Err(Error::TooManyEdges { edges: 501 })));
}
