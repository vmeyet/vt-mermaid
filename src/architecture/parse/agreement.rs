//! Agreement with mermaid itself on every corpus architecture diagram, from the oracle's committed results: level A
//! (accepts and refuses the same sources) and level B (the same groups, services, junctions, edges and alignments).
//!
//! `cargo test --lib architecture::parse::agreement -- --nocapture` prints the scores and every disagreement.

use std::fs;
use std::path::Path;

use serde_json::Value;

use super::db::{ArchitectureDiagram, Axis, End, Icon, NodeKind};
use super::lexer::Side;
use super::{Limits, parse};
use crate::source::sanitized;

/// Mermaid has no limit of its own on an architecture diagram.
const MERMAID: Limits = Limits { bytes: usize::MAX, nodes: usize::MAX, edges: usize::MAX };

#[derive(Debug)]
struct Scores {
    cases: usize,
    level_a: usize,
    compared: usize,
    level_b: usize,
    disagreements: Vec<String>,
}

#[test]
fn the_parser_agrees_with_mermaid_on_the_corpus() {
    let scores = scores();

    println!("level A: {}/{} cases", scores.level_a, scores.cases);
    println!("level B: {}/{} cases both accept", scores.level_b, scores.compared);
    println!("{}", scores.disagreements.join("\n"));
    assert_eq!((scores.level_a, scores.level_b), (scores.cases, scores.compared));
}

fn scores() -> Scores {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let verdicts = json(&root.join("oracle/results/parse.json"));
    let meanings = json(&root.join("oracle/results/architecture.json"));
    let mut scores = Scores { cases: 0, level_a: 0, compared: 0, level_b: 0, disagreements: Vec::new() };
    for (path, verdict) in verdicts["cases"].as_object().unwrap().iter().filter(|(path, _)| path.starts_with("architecture/")) {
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
        if let (Some(meaning), Ok(diagram)) = (meanings["cases"].get(path), &parsed) {
            scores.compared += 1;
            let (ours, theirs) = (meaning_of(diagram), comparable(meaning));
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

fn text(value: &Value) -> String {
    optional(value.as_str())
}

fn optional(text: Option<&str>) -> String {
    text.map_or_else(|| "-".to_owned(), sanitized)
}

/// The oracle's meaning, each part one line, texts made comparable.
fn comparable(meaning: &Value) -> Vec<String> {
    let list = |key: &str| meaning[key].as_array().unwrap().iter();
    let end = |end: &Value| format!("{:?} {} {} {}", text(&end["id"]), text(&end["dir"]), end["into"], end["group"]);
    list("groups")
        .map(|group| {
            format!("group {:?} {:?} {:?} {:?}", text(&group["id"]), text(&group["icon"]), text(&group["title"]), text(&group["parent"]))
        })
        .chain(list("services").map(|service| {
            format!(
                "service {:?} {:?} {:?} {:?} {:?}",
                text(&service["id"]),
                text(&service["icon"]),
                text(&service["iconText"]),
                text(&service["title"]),
                text(&service["group"])
            )
        }))
        .chain(list("junctions").map(|junction| format!("junction {:?} {:?}", text(&junction["id"]), text(&junction["group"]))))
        .chain(list("edges").map(|edge| format!("edge {} {} {:?}", end(&edge["lhs"]), end(&edge["rhs"]), text(&edge["title"]))))
        .chain(list("alignments").map(|alignment| {
            let members: Vec<String> = alignment["members"].as_array().unwrap().iter().map(text).collect();
            format!("align {} {members:?}", text(&alignment["direction"]))
        }))
        .collect()
}

fn meaning_of(diagram: &ArchitectureDiagram) -> Vec<String> {
    let end = |end: &End| format!("{:?} {} {} {}", sanitized(&end.id), side_name(end.side), end.arrow, end.at_group);
    let groups = diagram.groups.iter().map(|group| {
        format!(
            "group {:?} {:?} {:?} {:?}",
            sanitized(&group.id),
            optional(group.icon.as_deref()),
            optional(group.title.as_deref()),
            optional(group.parent.as_deref())
        )
    });
    let nodes = diagram.nodes.iter().map(|node| match &node.kind {
        NodeKind::Service { icon, title } => {
            let (named, text) = match icon {
                Some(Icon::Named(name)) => (Some(name.as_str()), None),
                Some(Icon::Text(text)) => (None, Some(text.as_str())),
                None => (None, None),
            };
            format!(
                "service {:?} {:?} {:?} {:?} {:?}",
                sanitized(&node.id),
                optional(named),
                optional(text),
                optional(title.as_deref()),
                optional(node.group.as_deref())
            )
        }
        NodeKind::Junction => format!("junction {:?} {:?}", sanitized(&node.id), optional(node.group.as_deref())),
    });
    let edges =
        diagram.edges.iter().map(|edge| format!("edge {} {} {:?}", end(&edge.from), end(&edge.to), optional(edge.title.as_deref())));
    let alignments = diagram.alignments.iter().map(|alignment| {
        let members: Vec<String> = alignment.members.iter().map(|member| sanitized(member)).collect();
        format!("align {} {members:?}", axis_name(alignment.axis))
    });
    groups.chain(nodes).chain(edges).chain(alignments).collect()
}

fn side_name(side: Side) -> &'static str {
    match side {
        Side::Left => "L",
        Side::Right => "R",
        Side::Top => "T",
        Side::Bottom => "B",
    }
}

fn axis_name(axis: Axis) -> &'static str {
    match axis {
        Axis::Row => "row",
        Axis::Column => "column",
    }
}
