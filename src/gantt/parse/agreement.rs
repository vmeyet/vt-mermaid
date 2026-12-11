//! Agreement with mermaid on every corpus gantt chart, from the oracle's committed results: level A (accepts and refuses
//! the same sources).
//!
//! `cargo test --lib gantt::parse::agreement -- --nocapture` prints the score and every disagreement.

use std::fs;
use std::path::Path;

use serde_json::Value;

use super::{Limits, parse};

/// Sources dated as only V8's free-form date parser reads them (`2019-09-1`, `202-12-01`, `0` for 2000), which mermaid
/// falls back to and this port does not: refused here, as the spec lists.
const NOT_ISO: [&str; 3] = [
    "gantt/e2e--diagrams-gantt-nightly-check-should-fail-rendering-a-gantt-chart-for-issue-1060-.mmd",
    "gantt/e2e--diagrams-gantt-nightly-check-should-handle-dates-with-year-typo-like-202-instead.mmd",
    "gantt/e2e--diagrams-gantt-nightly-check-should-handle-seconds-only-format-with-tickinterval.mmd",
];

/// Mermaid has no limit of its own on a gantt chart.
const MERMAID: Limits = Limits { bytes: usize::MAX, tasks: usize::MAX, steps: usize::MAX };

/// Every case agrees today but those listed; a change that breaks one, or mends a listed one, lists it.
#[test]
fn the_parser_agrees_with_mermaid_on_the_corpus_but_where_listed() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let verdicts: Value = serde_json::from_str(&fs::read_to_string(root.join("oracle/results/parse.json")).unwrap()).unwrap();
    let cases: Vec<_> = verdicts["cases"].as_object().unwrap().iter().filter(|(path, _)| path.starts_with("gantt/")).collect();
    let mut disagreements = Vec::new();
    for &(path, verdict) in &cases {
        let parsed = parse(&fs::read_to_string(root.join("corpus").join(path)).unwrap(), MERMAID);
        let accepts = verdict["accepted"].as_bool().unwrap();
        if (accepts == parsed.is_ok()) == NOT_ISO.contains(&path.as_str()) {
            disagreements.push(format!("A {path}: mermaid {}, here {:?}", if accepts { "accepts" } else { "refuses" }, parsed.err()));
        }
    }

    println!("level A: {}/{} cases, {} listed apart", cases.len() - NOT_ISO.len() - disagreements.len(), cases.len(), NOT_ISO.len());
    assert!(disagreements.is_empty(), "{}", disagreements.join("\n"));
}
