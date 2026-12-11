//! Agreement with mermaid's parser on every corpus git graph, from the oracle's committed results: level A (reads and
//! refuses the same sources).
//! A source mermaid's parser reads but its db refuses counts as read: the db is not ported yet.
//!
//! `cargo test --lib git::parse::agreement -- --nocapture` prints the score and every disagreement.

use std::fs;
use std::path::Path;

use serde_json::Value;

use super::parse;

/// Every case agrees today; a change that breaks one lists it.
#[test]
fn the_parser_agrees_with_mermaid_on_the_corpus() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let verdicts: Value = serde_json::from_str(&fs::read_to_string(root.join("oracle/results/parse.json")).unwrap()).unwrap();
    let cases: Vec<_> = verdicts["cases"].as_object().unwrap().iter().filter(|(path, _)| path.starts_with("git/")).collect();
    let mut disagreements = Vec::new();
    for &(path, verdict) in &cases {
        let parsed = parse(&fs::read_to_string(root.join("corpus").join(path)).unwrap());
        let reads = mermaid_reads(verdict);
        if reads != parsed.is_ok() {
            disagreements.push(format!("A {path}: mermaid {}, here {:?}", if reads { "reads" } else { "refuses" }, parsed.err()));
        }
    }

    println!("level A: {}/{} cases", cases.len() - disagreements.len(), cases.len());
    assert!(disagreements.is_empty(), "{}", disagreements.join("\n"));
}

/// Whether mermaid's parser reads the source, whatever its db then makes of it.
fn mermaid_reads(verdict: &Value) -> bool {
    verdict["accepted"].as_bool().unwrap() || !verdict["error"].as_str().unwrap().starts_with("Parsing failed")
}
