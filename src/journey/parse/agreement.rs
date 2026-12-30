//! Agreement with mermaid itself on every corpus journey, from the oracle's committed results: level A (accepts and
//! refuses the same sources) and level B (the same title, sections and tasks with their scores and actors).

use serde_json::Value;

use super::db::Journey;
use super::score::Score;
use super::{Limits, parse};
use crate::agreement::{assert_agrees, sanitized};

/// Mermaid has no limit of its own on a journey.
const MERMAID: Limits = Limits { bytes: usize::MAX, tasks: usize::MAX };

#[test]
fn the_parser_agrees_with_mermaid_on_the_corpus() {
    assert_agrees("journey", |source| parse(source, MERMAID), meaning_of, comparable);
}

/// The oracle's meaning, each part one line, texts made comparable.
fn comparable(meaning: &Value) -> Vec<String> {
    let text = |value: &Value| sanitized(value.as_str().unwrap());
    let texts = |values: &Value| values.as_array().unwrap().iter().map(text).collect::<Vec<_>>();
    let task = |task: &Value| {
        let value = Score::read(task["score"].as_str().unwrap()).value;
        format!("task {:?} {:?} {value} {:?}", text(&task["section"]), text(&task["name"]), texts(&task["actors"]))
    };
    let mut lines = vec![format!("title {:?}", text(&meaning["title"]))];
    lines.extend(texts(&meaning["sections"]).into_iter().map(|section| format!("section {section:?}")));
    lines.extend(meaning["tasks"].as_array().unwrap().iter().map(task));
    lines
}

fn meaning_of(journey: &Journey) -> Vec<String> {
    let title = journey.title.as_deref().map(sanitized).unwrap_or_default();
    let mut lines = vec![format!("title {title:?}")];
    lines.extend(journey.sections.iter().map(|section| format!("section {:?}", sanitized(section))));
    lines.extend(journey.tasks.iter().map(|task| {
        let section = task.section.map(|index| sanitized(&journey.sections[index])).unwrap_or_default();
        let actors: Vec<String> = task.actors.iter().map(|actor| sanitized(actor)).collect();
        format!("task {section:?} {:?} {} {actors:?}", sanitized(&task.name), task.score.value)
    }));
    lines
}
