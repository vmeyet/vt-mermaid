//! Agreement with mermaid itself on every corpus mindmap, from the oracle's committed results: level A (accepts and
//! refuses the same sources) and level B (the same topics under the same parents, in the same order).
//!
//! `cargo test --lib mindmap::parse::agreement -- --nocapture` prints the scores and every disagreement.

use std::fs;
use std::path::Path;

use serde_json::Value;

use super::db::{Shape, Topic};
use super::{Limits, parse};
use crate::agreement::sanitized;

/// Mermaid has no limit of its own on a mindmap.
const MERMAID: Limits = Limits { bytes: usize::MAX, topics: usize::MAX };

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
    let meanings = json(&root.join("oracle/results/mindmap.json"));
    let mut scores = Scores { cases: 0, level_a: 0, compared: 0, level_b: 0, disagreements: Vec::new() };
    for (path, verdict) in verdicts["cases"].as_object().unwrap().iter().filter(|(path, _)| path.starts_with("mindmap/")) {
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
        if let (Some(meaning), Ok(topics)) = (meanings["cases"].get(path), &parsed) {
            scores.compared += 1;
            let (ours, theirs) = (meaning_of(topics), comparable(meaning));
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
