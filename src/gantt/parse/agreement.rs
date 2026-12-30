//! Agreement with mermaid itself on every corpus gantt chart, from the oracle's committed results: level A (accepts and
//! refuses the same sources) and level B (the same title, axis format, tick interval, weekday, sections, and tasks with
//! their id, name, section, dates and tags).
//!
//! mermaid works a gantt's dates out only once it draws it, and may fail there: a source counts as accepted when it
//! parses and its tasks' dates are worked out.

use serde_json::Value;

use super::db::Gantt;
use super::{Limits, parse};
use crate::agreement::{assert_agrees, sanitized};

/// Mermaid has no limit of its own on a gantt chart.
const MERMAID: Limits = Limits { bytes: usize::MAX, tasks: usize::MAX, steps: usize::MAX };

#[test]
fn the_parser_agrees_with_mermaid_on_the_corpus() {
    assert_agrees("gantt", |source| parse(source, MERMAID), meaning_of, comparable);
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
