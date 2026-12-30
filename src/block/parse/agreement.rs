//! Agreement with mermaid itself on every corpus block diagram, from the oracle's committed results: level A (accepts
//! and refuses the same sources) and level B (the same blocks, nested the same way, the same edges and the same styles).

use serde_json::Value;

use super::db::{Arrow, Block, BlockDiagram, Head, Shape, Stroke};
use super::lexer::Direction;
use super::{Limits, read};
use crate::agreement::{assert_agrees, defined, given, sanitized, style_classes, text};

/// Mermaid has no limit of its own on a block diagram.
const MERMAID: Limits = Limits { nodes: usize::MAX, edges: usize::MAX, columns: usize::MAX };

#[test]
fn the_parser_agrees_with_mermaid_on_the_corpus() {
    assert_agrees("block", |prepared| read(prepared, MERMAID), meaning_of, comparable);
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
                "block {parent:?} {:?} {:?} {} {} {} {directions:?} {}",
                text(&block["id"]),
                text(&block["label"]),
                text(&block["type"]),
                block["width"].as_u64().unwrap_or(1),
                columns(&block["columns"]),
                given(block)
            ));
            blocks(&text(&block["id"]), &block["children"], lines);
        }
    }
    let mut lines = vec![format!("columns {}", columns(&meaning["columns"]))];
    blocks("root", &meaning["blocks"], &mut lines);
    lines.extend(style_classes(&meaning["styleClasses"]));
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
                "block {parent:?} {:?} {:?} {} {} {} {directions:?} {:?}",
                sanitized(&block.id),
                sanitized(&block.label),
                shape_name(block.shape),
                block.width,
                columns_name(block.columns),
                block.styling
            ));
            blocks(&sanitized(&block.id), &block.children, lines);
        }
    }
    let mut lines = vec![format!("columns {}", columns_name(diagram.columns))];
    blocks("root", &diagram.blocks, &mut lines);
    lines.extend(defined(&diagram.classes));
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
