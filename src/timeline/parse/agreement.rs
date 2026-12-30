//! Agreement with mermaid itself on every corpus timeline, from the oracle's committed results: level A (accepts and
//! refuses the same sources) and level B (the same direction, title, sections and periods with their events).

use serde_json::Value;

use super::db::Timeline;
use super::lexer::Direction;
use super::{Limits, parse};
use crate::agreement::{assert_agrees, sanitized};

/// Mermaid has no limit of its own on a timeline.
const MERMAID: Limits = Limits { bytes: usize::MAX, events: usize::MAX };

#[test]
fn the_parser_agrees_with_mermaid_on_the_corpus() {
    assert_agrees("timeline", |source| parse(source, MERMAID), meaning_of, comparable);
}

/// The oracle's meaning, each part one line, texts made comparable.
fn comparable(meaning: &Value) -> Vec<String> {
    let text = |value: &Value| sanitized(value.as_str().unwrap());
    let texts = |values: &Value| values.as_array().unwrap().iter().map(text).collect::<Vec<_>>();
    let mut lines = vec![format!("direction {}", meaning["direction"].as_str().unwrap()), format!("title {:?}", text(&meaning["title"]))];
    lines.extend(texts(&meaning["sections"]).into_iter().map(|section| format!("section {section:?}")));
    lines.extend(
        meaning["periods"]
            .as_array()
            .unwrap()
            .iter()
            .map(|period| format!("period {:?} {:?} {:?}", text(&period["section"]), text(&period["text"]), texts(&period["events"]))),
    );
    lines
}

fn meaning_of(timeline: &Timeline) -> Vec<String> {
    let direction = match timeline.direction {
        Direction::LeftRight => "LR",
        Direction::TopDown => "TD",
    };
    let title = timeline.title.as_deref().map(sanitized).unwrap_or_default();
    let mut lines = vec![format!("direction {direction}"), format!("title {title:?}")];
    lines.extend(timeline.sections.iter().map(|section| format!("section {:?}", sanitized(section))));
    lines.extend(timeline.periods.iter().map(|period| {
        let section = period.section.map(|index| sanitized(&timeline.sections[index])).unwrap_or_default();
        let events: Vec<String> = period.events.iter().map(|event| sanitized(event)).collect();
        format!("period {section:?} {:?} {events:?}", sanitized(&period.text))
    }));
    lines
}
