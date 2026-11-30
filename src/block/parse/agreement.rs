//! Agreement with mermaid itself on every corpus block diagram, from the oracle's committed results: level A (accepts
//! and refuses the same sources) and level B (the same blocks, nested the same way, and the same edges).
//!
//! `cargo test --lib block::parse::agreement -- --nocapture` prints the scores and every disagreement.

use std::fs;
use std::path::Path;

use serde_json::Value;

use super::db::{Arrow, Block, BlockDiagram, Head, Shape, Stroke};
use super::lexer::Direction;
use super::{Limits, parse};
use crate::source::sanitized;

/// Mermaid has no limit of its own on a block diagram.
const MERMAID: Limits = Limits { bytes: usize::MAX, nodes: usize::MAX, edges: usize::MAX, columns: usize::MAX };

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
    let meanings = json(&root.join("oracle/results/block.json"));
    let mut scores = Scores { cases: 0, level_a: 0, compared: 0, level_b: 0, disagreements: Vec::new() };
    for (path, verdict) in verdicts["cases"].as_object().unwrap().iter().filter(|(path, _)| path.starts_with("block/")) {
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
    value.as_str().map_or_else(|| "-".to_owned(), sanitized)
}

/// Mermaid's columns: `-1`, set by `columns auto`, and none both fit the blocks on one row.
fn columns(value: &Value) -> String {
    columns_name(value.as_u64().and_then(|columns| usize::try_from(columns).ok()))
}

fn columns_name(columns: Option<usize>) -> String {
    columns.map_or_else(|| "auto".to_owned(), |columns| columns.to_string())
}

/// The oracle's meaning, each part one line, a block's after its parent's, texts made comparable; a width mermaid
/// leaves unset is the 1 its layout reads it as.
fn comparable(meaning: &Value) -> Vec<String> {
    fn blocks(parent: &str, held: &Value, lines: &mut Vec<String>) {
        for block in held.as_array().unwrap() {
            let directions: Vec<String> = block["directions"].as_array().unwrap().iter().map(text).collect();
            lines.push(format!(
                "block {parent:?} {:?} {:?} {} {} {} {directions:?}",
                text(&block["id"]),
                text(&block["label"]),
                text(&block["type"]),
                block["width"].as_u64().unwrap_or(1),
                columns(&block["columns"])
            ));
            blocks(&text(&block["id"]), &block["children"], lines);
        }
    }
    let mut lines = vec![format!("columns {}", columns(&meaning["columns"]))];
    blocks("root", &meaning["blocks"], &mut lines);
    lines.extend(meaning["edges"].as_array().unwrap().iter().map(|edge| {
        format!(
            "edge {:?} {:?} {:?} {} {} {} {}",
            text(&edge["start"]),
            text(&edge["end"]),
            text(&edge["label"]),
            text(&edge["arrowTypeStart"]),
            text(&edge["arrowTypeEnd"]),
            text(&edge["thickness"]),
            text(&edge["pattern"])
        )
    }));
    lines
}

fn meaning_of(diagram: &BlockDiagram) -> Vec<String> {
    fn blocks(parent: &str, held: &[Block], lines: &mut Vec<String>) {
        for block in held {
            let directions: Vec<&str> = block.directions.iter().map(|&direction| direction_name(direction)).collect();
            lines.push(format!(
                "block {parent:?} {:?} {:?} {} {} {} {directions:?}",
                sanitized(&block.id),
                sanitized(&block.label),
                shape_name(block.shape),
                block.width,
                columns_name(block.columns)
            ));
            blocks(&sanitized(&block.id), &block.children, lines);
        }
    }
    let mut lines = vec![format!("columns {}", columns_name(diagram.columns))];
    blocks("root", &diagram.blocks, &mut lines);
    lines.extend(diagram.edges.iter().map(|edge| {
        let Arrow { start, end, stroke } = edge.arrow;
        let (thickness, pattern) = match stroke {
            Stroke::Normal => ("normal", "solid"),
            Stroke::Thick => ("thick", "solid"),
            Stroke::Dotted => ("normal", "dotted"),
        };
        format!(
            "edge {:?} {:?} {:?} {} {} {thickness} {pattern}",
            sanitized(&edge.from),
            sanitized(&edge.to),
            sanitized(&edge.label),
            start.map_or("arrow_open", head_name),
            end.map_or("", head_name)
        )
    }));
    lines
}

fn shape_name(shape: Shape) -> &'static str {
    match shape {
        Shape::Plain => "na",
        Shape::Square => "square",
        Shape::Round => "round",
        Shape::Circle => "circle",
        Shape::RectLeftInvArrow => "rect_left_inv_arrow",
        Shape::Diamond => "diamond",
        Shape::Hexagon => "hexagon",
        Shape::Stadium => "stadium",
        Shape::Subroutine => "subroutine",
        Shape::Cylinder => "cylinder",
        Shape::DoubleCircle => "doublecircle",
        Shape::LeanRight => "lean_right",
        Shape::LeanLeft => "lean_left",
        Shape::Trapezoid => "trapezoid",
        Shape::InvTrapezoid => "inv_trapezoid",
        Shape::BlockArrow => "block_arrow",
        Shape::Composite => "composite",
        Shape::Space => "space",
    }
}

fn head_name(head: Head) -> &'static str {
    match head {
        Head::Point => "arrow_point",
        Head::Cross => "arrow_cross",
        Head::Circle => "arrow_circle",
    }
}

fn direction_name(direction: Direction) -> &'static str {
    match direction {
        Direction::Right => "right",
        Direction::Left => "left",
        Direction::X => "x",
        Direction::Y => "y",
        Direction::Up => "up",
        Direction::Down => "down",
    }
}
