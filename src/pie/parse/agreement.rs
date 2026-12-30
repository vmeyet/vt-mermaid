//! Agreement with mermaid itself on every corpus pie chart, from the oracle's committed results: level A (accepts and
//! refuses the same sources) and level B (the same title, `showData` and slices).

use serde_json::Value;

use super::db::Pie;
use super::{Limits, read};
use crate::agreement::{assert_agrees, sanitized};

/// Mermaid has no limit of its own on a pie chart.
const MERMAID: Limits = Limits { slices: usize::MAX };

#[test]
fn the_parser_agrees_with_mermaid_on_the_corpus() {
    assert_agrees("pie", |prepared| read(prepared, MERMAID), meaning_of, comparable);
}

/// The oracle's meaning, each part one line, texts made comparable.
fn comparable(meaning: &Value) -> Vec<String> {
    let text = |value: &Value| sanitized(value.as_str().unwrap());
    let slice = |slice: &Value| {
        let value: f64 = slice["value"].as_str().unwrap().parse().unwrap();
        format!("slice {:?} {value}", text(&slice["label"]))
    };
    let mut lines = vec![format!("title {:?}", text(&meaning["title"])), format!("show data {}", meaning["showData"])];
    lines.extend(meaning["slices"].as_array().unwrap().iter().map(slice));
    lines
}

fn meaning_of(pie: &Pie) -> Vec<String> {
    let title = pie.title.as_deref().map(sanitized).unwrap_or_default();
    let mut lines = vec![format!("title {title:?}"), format!("show data {}", pie.show_data)];
    lines.extend(pie.slices.iter().map(|slice| format!("slice {:?} {}", sanitized(&slice.label), slice.value)));
    lines
}
