//! Agreement with mermaid itself on every corpus mindmap, from the oracle's committed results: level A, it accepts and
//! refuses the same sources.
//!
//! `cargo test --lib mindmap::parse::agreement -- --nocapture` prints the score and every disagreement.

use std::fs;
use std::path::Path;

use serde_json::Value;

use super::parse;

/// How mermaid's db, not read here yet, refuses a second root its grammar accepts.
const SECOND_ROOT: &str = "There can be only one root.";

#[derive(Debug)]
struct Scores {
    cases: usize,
    level_a: usize,
    disagreements: Vec<String>,
}

/// Every case agrees today; a change that breaks one lists it.
#[test]
fn the_parser_agrees_with_mermaid_on_the_corpus() {
    let scores = scores();

    println!("level A: {}/{} cases", scores.level_a, scores.cases);
    assert!(scores.disagreements.is_empty(), "{}", scores.disagreements.join("\n"));
}

fn scores() -> Scores {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let verdicts = json(&root.join("oracle/results/parse.json"));
    let mut scores = Scores { cases: 0, level_a: 0, disagreements: Vec::new() };
    for (path, verdict) in verdicts["cases"].as_object().unwrap().iter().filter(|(path, _)| path.starts_with("mindmap/")) {
        let source = fs::read_to_string(root.join("corpus").join(path)).unwrap();
        let parsed = parse(&source);
        let refused_by_the_db = verdict["error"].as_str().is_some_and(|error| error.starts_with(SECOND_ROOT));
        let mermaid_accepts = verdict["accepted"].as_bool().unwrap() || refused_by_the_db;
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
    }
    scores
}

fn json(path: &Path) -> Value {
    serde_json::from_str(&fs::read_to_string(path).unwrap()).unwrap()
}
