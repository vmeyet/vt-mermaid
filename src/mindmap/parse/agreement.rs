//! Agreement with mermaid itself on every corpus mindmap, from the oracle's committed results: level A (accepts and
//! refuses the same sources) and level B (the same topics under the same parents, in the same order).

use serde_json::Value;

use super::db::{Shape, Topic};
use super::{Limits, parse};
use crate::agreement::{assert_agrees, sanitized};

/// Mermaid has no limit of its own on a mindmap.
const MERMAID: Limits = Limits { bytes: usize::MAX, topics: usize::MAX };

#[test]
fn the_parser_agrees_with_mermaid_on_the_corpus() {
    assert_agrees("mindmap", |source| parse(source, MERMAID), |topics| meaning_of(topics), comparable);
}

/// The oracle's meaning, each topic one line, texts made comparable.
fn comparable(meaning: &Value) -> Vec<String> {
    let text = |value: &Value| value.as_str().map(sanitized);
    let topic = |topic: &Value| {
        let [id, label, shape, icon, class] = ["id", "text", "shape", "icon", "class"].map(|field| text(&topic[field]));
        line(topic["parent"].as_u64(), &[id, label, shape, icon, class])
    };
    meaning["topics"].as_array().unwrap().iter().map(topic).collect()
}

fn meaning_of(topics: &[Topic]) -> Vec<String> {
    let text = |text: &str| Some(sanitized(text));
    let topic = |topic: &Topic| {
        let written = [topic.icon.as_deref(), topic.class.as_deref()].map(|decoration| decoration.map(sanitized));
        let [icon, class] = written;
        line(
            topic.parent.map(|parent| u64::try_from(parent).unwrap()),
            &[text(&topic.id), text(&topic.text), text(shape_name(topic.shape)), icon, class],
        )
    };
    topics.iter().map(topic).collect()
}

/// A topic's parent, then its id, text, shape, icon and class.
fn line(parent: Option<u64>, texts: &[Option<String>; 5]) -> String {
    format!("{parent:?} {texts:?}")
}

/// How mermaid's `type2Str` writes it.
fn shape_name(shape: Shape) -> &'static str {
    match shape {
        Shape::Plain => "no-border",
        Shape::Rounded => "rounded-rect",
        Shape::Square => "rect",
        Shape::Circle => "circle",
        Shape::Cloud => "cloud",
        Shape::Bang => "bang",
        Shape::Hexagon => "hexgon",
    }
}
