//! Agreement with mermaid itself on every corpus journey, from the oracle's committed results: level A (accepts and
//! refuses the same sources) and level B (the same title, sections and tasks with their scores and actors).
//!
//! `cargo test --lib journey::parse::agreement -- --nocapture` prints the scores and every disagreement.

use std::fs;
use std::path::Path;

use serde_json::Value;

use super::db::Journey;
use super::score::Score;
use super::{Limits, parse};
use crate::source::sanitized;

/// Mermaid has no limit of its own on a journey.
const MERMAID: Limits = Limits { bytes: usize::MAX, tasks: usize::MAX };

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
    let meanings = json(&root.join("oracle/results/journey.json"));
    let mut scores = Scores { cases: 0, level_a: 0, compared: 0, level_b: 0, disagreements: Vec::new() };
    for (path, verdict) in verdicts["cases"].as_object().unwrap().iter().filter(|(path, _)| path.starts_with("journey/")) {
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
        if let (Some(meaning), Ok(journey)) = (meanings["cases"].get(path), &parsed) {
            scores.compared += 1;
            let (ours, theirs) = (meaning_of(journey), comparable(meaning));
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
