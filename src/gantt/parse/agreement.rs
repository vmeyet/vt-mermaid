//! Agreement with mermaid itself on every corpus gantt chart, from the oracle's committed results: level A (accepts and
//! refuses the same sources) and level B (the same title, axis format, tick interval, weekday, sections, and tasks with
//! their id, name, section, dates and tags).
//!
//! mermaid works a gantt's dates out only once it draws it, and may fail there: a source counts as accepted when it
//! parses and its tasks' dates are worked out.
//!
//! `cargo test --lib gantt::parse::agreement -- --nocapture` prints the scores and every disagreement.

use std::fs;
use std::path::Path;

use serde_json::Value;

use super::db::Gantt;
use super::{Limits, parse};
use crate::source::sanitized;

/// Sources dated as only V8's free-form date parser reads them (`2019-09-1`, `202-12-01`, `0` for 2000), which mermaid
/// falls back to and this port does not: refused here, as the spec lists.
const NOT_ISO: [&str; 3] = [
    "gantt/e2e--diagrams-gantt-nightly-check-should-fail-rendering-a-gantt-chart-for-issue-1060-.mmd",
    "gantt/e2e--diagrams-gantt-nightly-check-should-handle-dates-with-year-typo-like-202-instead.mmd",
    "gantt/e2e--diagrams-gantt-nightly-check-should-handle-seconds-only-format-with-tickinterval.mmd",
];

/// Mermaid has no limit of its own on a gantt chart.
const MERMAID: Limits = Limits { bytes: usize::MAX, tasks: usize::MAX, steps: usize::MAX };

#[derive(Debug)]
struct Scores {
    cases: usize,
    level_a: usize,
    listed: usize,
    compared: usize,
    level_b: usize,
    disagreements: Vec<String>,
}

/// Every case agrees today but those listed; a change that breaks one, or mends a listed one, lists it.
#[test]
fn the_parser_agrees_with_mermaid_on_the_corpus_but_where_listed() {
    let scores = scores();

    println!("level A: {}/{} cases, {} listed apart", scores.level_a, scores.cases, scores.listed);
    println!("level B: {}/{} cases both accept", scores.level_b, scores.compared);
    assert!(scores.disagreements.is_empty(), "{}", scores.disagreements.join("\n"));
}

fn scores() -> Scores {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let verdicts = json(&root.join("oracle/results/parse.json"));
    let meanings = json(&root.join("oracle/results/gantt.json"));
    let mut scores = Scores { cases: 0, level_a: 0, listed: 0, compared: 0, level_b: 0, disagreements: Vec::new() };
    for (path, verdict) in verdicts["cases"].as_object().unwrap().iter().filter(|(path, _)| path.starts_with("gantt/")) {
        let source = fs::read_to_string(root.join("corpus").join(path)).unwrap();
        let parsed = parse(&source, MERMAID);
        let meaning = meanings["cases"].get(path).filter(|meaning| meaning.get("error").is_none());
        let mermaid_accepts = verdict["accepted"].as_bool().unwrap() && meaning.is_some();
        scores.cases += 1;
        let listed = NOT_ISO.contains(&path.as_str());
        if mermaid_accepts == parsed.is_ok() && !listed {
            scores.level_a += 1;
        } else if listed && mermaid_accepts && parsed.is_err() {
            scores.listed += 1;
        } else {
            scores.disagreements.push(format!(
                "A {path}: mermaid {}, here {:?}",
                if mermaid_accepts { "accepts" } else { "refuses" },
                parsed.as_ref().err()
            ));
        }
        if let (Some(meaning), Ok(gantt)) = (meaning, &parsed) {
            scores.compared += 1;
            let ours = meaning_of(gantt);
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
    let text = |value: &Value| sanitized(value.as_str().unwrap_or_default());
    let mut lines = vec![
        format!("title {:?}", text(&meaning["title"])),
        format!("axisFormat {:?}", text(&meaning["axisFormat"])),
        format!("tickInterval {:?}", text(&meaning["tickInterval"])),
        format!("weekday {}", meaning["weekday"].as_str().unwrap()),
    ];
    lines.extend(meaning["sections"].as_array().unwrap().iter().map(|section| format!("section {:?}", text(section))));
    lines.extend(meaning["tasks"].as_array().unwrap().iter().map(|task| {
        let tags: Vec<&str> = task["tags"].as_array().unwrap().iter().map(|tag| tag.as_str().unwrap()).collect();
        format!(
            "task {:?} {:?} {:?} {} {} {} {tags:?}",
            text(&task["id"]),
            text(&task["name"]),
            text(&task["section"]),
            task["start"],
            task["end"],
            task["renderEnd"]
        )
    }));
    lines
}

fn meaning_of(gantt: &Gantt) -> Vec<String> {
    let text = |text: Option<&String>| text.map(|text| sanitized(text)).unwrap_or_default();
    let mut lines = vec![
        format!("title {:?}", text(gantt.title.as_ref())),
        format!("axisFormat {:?}", text(gantt.axis_format.as_ref())),
        format!("tickInterval {:?}", text(gantt.tick_interval.as_ref())),
        format!("weekday {}", format!("{:?}", gantt.weekday).to_lowercase()),
    ];
    lines.extend(gantt.sections.iter().map(|section| format!("section {:?}", sanitized(section))));
    lines.extend(gantt.tasks.iter().map(|task| {
        let section = text(task.section.map(|index| &gantt.sections[index]));
        let tags = task.tags;
        let named = [(tags.active, "active"), (tags.done, "done"), (tags.crit, "crit"), (tags.milestone, "milestone"), (tags.vert, "vert")];
        let tags: Vec<&str> = named.iter().filter(|(on, _)| *on).map(|(_, tag)| *tag).collect();
        let drawn_end = task.drawn_end.map_or_else(|| "null".to_owned(), |end| end.millis().to_string());
        format!(
            "task {:?} {:?} {section:?} {} {} {drawn_end} {tags:?}",
            sanitized(&task.id),
            sanitized(&task.name),
            task.start.millis(),
            task.end.millis()
        )
    }));
    lines
}
