//! Agreement with mermaid itself on every corpus state diagram, from the oracle's committed results: level A (accepts
//! and refuses the same sources) and level B (the same nodes, edges and styles mermaid's renderer is handed).

use std::collections::HashMap;

use serde_json::Value;

use super::db::{Shape, Side};
use super::{Diagram, Limits, read};
use crate::agreement::{assert_agrees, defined, given, sanitized, style_classes, text};
use crate::source::direction::Direction;

/// Mermaid has no limit of its own on a state diagram.
const MERMAID: Limits = Limits { nodes: usize::MAX, edges: usize::MAX };

#[test]
fn the_parser_agrees_with_mermaid_on_the_corpus() {
    assert_agrees("state", |prepared| read(prepared, MERMAID), meaning_of, comparable);
}

fn comparable(meaning: &Value) -> Vec<String> {
    let name = |value: &Value| value.as_str().unwrap_or("-").to_owned();
    let mut lines = vec![format!("direction {}", meaning["direction"].as_str().unwrap())];
    lines.extend(meaning["nodes"].as_array().unwrap().iter().map(|node| {
        let descriptions: Vec<String> = node["description"].as_array().unwrap().iter().map(text).collect();
        format!(
            "node {} {:?} {} {descriptions:?} {} {} {} {} {}",
            name(&node["id"]),
            text(&node["label"]),
            name(&node["shape"]),
            name(&node["parent"]),
            node["group"].as_bool().unwrap(),
            name(&node["dir"]),
            name(&node["position"]),
            given(node)
        )
    }));
    lines.extend(meaning["edges"].as_array().unwrap().iter().map(|edge| {
        format!("edge {} {} {:?} {}", name(&edge["start"]), name(&edge["end"]), text(&edge["label"]), name(&edge["arrowhead"]))
    }));
    lines.extend(style_classes(&meaning["styleClasses"]));
    lines
}

fn meaning_of(diagram: &Diagram) -> Vec<String> {
    let mut regions = Regions::default();
    let mut lines = vec![format!("direction {:?}", diagram.direction)];
    lines.extend(diagram.nodes.iter().map(|node| {
        let descriptions: Vec<String> = node.descriptions.iter().map(|line| sanitized(line)).collect();
        let id = regions.named(&node.id);
        let label = regions.named(&node.label);
        let parent = node.parent.as_deref().map_or_else(|| "-".to_owned(), |parent| regions.named(parent));
        format!(
            "node {id} {:?} {} {descriptions:?} {parent} {} {} {} {:?}",
            sanitized(&label),
            node.shape.map_or("-", shape_name),
            node.group,
            node.direction.map_or_else(|| "-".to_owned(), |direction: Direction| format!("{direction:?}")),
            node.side.map_or("-", |side| if side == Side::Left { "left of" } else { "right of" }),
            diagram.styling.given_to(&node.id)
        )
    }));
    lines.extend(diagram.edges.iter().map(|edge| {
        let (start, end) = (regions.named(&edge.start), regions.named(&edge.end));
        format!("edge {start} {end} {:?} {}", sanitized(&edge.label), if edge.note { "none" } else { "normal" })
    }));
    lines.extend(defined(diagram.styling.classes()));
    lines
}

/// The oracle's names for the regions mermaid names at random, `id-<n>` in the order they appear.
#[derive(Debug, Default)]
struct Regions(HashMap<String, usize>);

impl Regions {
    fn named(&mut self, text: &str) -> String {
        let Some(start) = text.find("id-region-") else { return text.to_owned() };
        let digits = text[start + 10..].find(|char: char| !char.is_ascii_digit()).map_or(text.len(), |end| start + 10 + end);
        let count = self.0.len();
        let number = *self.0.entry(text[start..digits].to_owned()).or_insert(count + 1);
        format!("{}id-{number}{}", &text[..start], &text[digits..])
    }
}

fn shape_name(shape: Shape) -> &'static str {
    match shape {
        Shape::Rect => "rect",
        Shape::RectWithTitle => "rectWithTitle",
        Shape::Start => "stateStart",
        Shape::End => "stateEnd",
        Shape::Fork => "fork",
        Shape::Join => "join",
        Shape::Choice => "choice",
        Shape::Divider => "divider",
        Shape::RoundedWithTitle => "roundedWithTitle",
        Shape::Note => "note",
        Shape::NoteGroup => "noteGroup",
    }
}
