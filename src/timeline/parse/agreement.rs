//! Agreement with mermaid itself on every corpus timeline, from the oracle's committed results: level A (accepts and
//! refuses the same sources) and level B (the same direction, title, sections and periods with their events).
//!
//! `cargo test --lib timeline::parse::agreement -- --nocapture` prints the scores and every disagreement.

use std::fs;
use std::path::Path;

use serde_json::Value;

use super::db::Timeline;
use super::lexer::Direction;
use super::{Limits, parse};
use crate::agreement::sanitized;

/// Mermaid has no limit of its own on a timeline.
const MERMAID: Limits = Limits { bytes: usize::MAX, events: usize::MAX };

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
    let meanings = json(&root.join("oracle/results/timeline.json"));
    let mut scores = Scores { cases: 0, level_a: 0, compared: 0, level_b: 0, disagreements: Vec::new() };
    for (path, verdict) in verdicts["cases"].as_object().unwrap().iter().filter(|(path, _)| path.starts_with("timeline/")) {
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
        if let (Some(meaning), Ok(timeline)) = (meanings["cases"].get(path), &parsed) {
            scores.compared += 1;
            let ours = meaning_of(timeline);
            let theirs = comparable(meaning);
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
