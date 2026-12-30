//! Edges from a block back to itself: the room their block keeps for them beside it, their way round and where their
//! label goes.
//!
//! A loop goes through the side of its block no rank follows: the right one when ranks go down or up, else the
//! bottom one. The loops of a block follow one another along that side, each with its label right of it.

use vt_canvas::{Direction, Point, Rect};

use super::{Extent, to_cells};
use crate::graph::diagram::{Diagram, Edge, End, Figure};
use crate::graph::route::Route;
use crate::graph::shape;

/// Cells along the side from where a loop leaves to where it comes back, both included.
const LENGTH: i32 = 3;

/// A loop laid out: its way round, and the room of its label.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Loop {
    pub(in crate::graph) route: Route,
    pub(in crate::graph) label: Option<Rect>,
}

impl Loop {
    /// The cells between its block and its way round, where a line would read as part of it.
    pub(in crate::graph) fn inside(&self) -> Rect {
        let cells = &self.route.cells[1..];
        let (left, top) = cells.iter().fold((u16::MAX, u16::MAX), |(left, top), cell| (left.min(cell.x), top.min(cell.y)));
        let (right, bottom) = cells.iter().fold((0, 0), |(right, bottom), cell| (right.max(cell.x), bottom.max(cell.y)));
        if self.route.arrival() == Direction::Left {
            Rect::new(left, top + 1, right.saturating_sub(left), bottom.saturating_sub(top + 1))
        } else {
            Rect::new(left + 1, top, right.saturating_sub(left + 1), bottom.saturating_sub(top))
        }
    }
}

/// A block grown so its loops have a cell of its side at each end, and the room it takes with them.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct Looped {
    pub(super) own: Extent,
    pub(super) with_loops: Extent,
}

/// The loops of one block, in the edges' order.
struct Loops<'a> {
    /// Whether they go through its right side, one under the other, else through its bottom side, side by side.
    beside: bool,
    laps: Vec<Lap<'a>>,
    /// Cells from its first corner to the cells of that side no edge joins, the rules of its compartments.
    rules: Vec<i32>,
}

/// One of them, in cells along the side from where the first one leaves.
struct Lap<'a> {
    index: usize,
    edge: &'a Edge,
    leaves: i32,
    comes_back: i32,
    /// Cells it goes away from the side, its corners included.
    reach: i32,
}

/// `own`, the size of `end` without its loops, with room for them.
pub(super) fn sized(diagram: &Diagram, end: End, own: Extent) -> Looped {
    let loops = Loops::of(diagram, end, own);
    if loops.laps.is_empty() {
        return Looped { own, with_loops: own };
    }
    let own = loops.grown(own);
    let first = loops.first(loops.side_of(own)).unwrap_or(1);
    let ends = loops.laps.iter().map(|lap| loops.extent(lap, first));
    let with_loops = ends.fold(own, |room, lap| {
        let (right, below) = if loops.beside { (own.width + lap.width, lap.height) } else { (lap.width, own.height + lap.height) };
        Extent { width: room.width.max(right), height: room.height.max(below) }
    });
    Looped { own, with_loops }
}

/// Every edge from a block back to itself laid out beside the block `rect` gives for its end, none for the others.
pub(super) fn laid(diagram: &Diagram, rect: impl Fn(End) -> Rect) -> Vec<Option<Loop>> {
    let mut laid = vec![None; diagram.edges.len()];
    for (index, edge) in diagram.edges.iter().enumerate().filter(|(_, edge)| diagram.goes_round(edge)) {
        if laid[index].is_some() {
            continue;
        }
        let block = rect(edge.from);
        let size = Extent { width: i32::from(block.width), height: i32::from(block.height) };
        let loops = Loops::of(diagram, edge.from, size);
        let first = loops.first(loops.side_of(size)).unwrap_or(1);
        for lap in &loops.laps {
            laid[lap.index] = Some(loops.round(lap, first, block));
        }
    }
    laid
}

impl<'a> Loops<'a> {
    fn of(diagram: &'a Diagram, end: End, own: Extent) -> Self {
        let beside = matches!(diagram.flow_around(end), Direction::Down | Direction::Up);
        let mut leaves = 0;
        let mut laps = Vec::new();
        for (index, edge) in diagram.edges.iter().enumerate().filter(|(_, edge)| edge.from == end && diagram.goes_round(edge)) {
            let comes_back = leaves + if beside { LENGTH.max(label(edge).height) } else { LENGTH } - 1;
            laps.push(Lap { index, edge, leaves, comes_back, reach: reach(edge, beside) });
            leaves = comes_back + 1 + gap_after(edge, beside);
        }
        Self { beside, laps, rules: if beside { rules(diagram, end, own) } else { Vec::new() } }
    }

    fn side_of(&self, own: Extent) -> i32 {
        if self.beside { own.height } else { own.width }
    }

    /// Cells along the side from its corner to where the first loop leaves, the loops in its middle or as near as the
    /// rules let them; none when the side, `length` cells long, is too short.
    fn first(&self, length: i32) -> Option<i32> {
        let last = self.laps.last()?.comes_back;
        let clear = |first: &i32| {
            self.laps.iter().all(|lap| ![first + lap.leaves, first + lap.comes_back].iter().any(|end| self.rules.contains(end)))
        };
        (1..length - 1 - last).filter(clear).min_by_key(|first| (2 * first + last + 1 - length).abs())
    }

    /// `own` with its side as short as holds every loop: past its last compartment nothing is in their way.
    fn grown(&self, own: Extent) -> Extent {
        let side = self.side_of(own);
        let longest = side + self.laps.last().map_or(0, |lap| lap.comes_back + 2);
        let side = (side..=longest).find(|&length| self.first(length).is_some()).unwrap_or(longest);
        if self.beside { Extent { height: side, ..own } } else { Extent { width: side, ..own } }
    }

    /// Cells `lap` and its texts take: past the right side and down from the block's top, else right from its left side
    /// and past the bottom one.
    fn extent(&self, lap: &Lap<'_>, first: i32) -> Extent {
        let label = label(lap.edge);
        if self.beside {
            let ends = [&lap.edge.start_label, &lap.edge.end_label].into_iter().flatten().map(|text| i32::from(text.width) + 1).max();
            let width = if label.width > 0 { lap.reach + 1 + label.width } else { lap.reach };
            return Extent { width: width.max(ends.unwrap_or(0)), height: 0 };
        }
        let width = first + lap.comes_back + 1 + if label.width > 0 { 1 + label.width } else { 0 };
        Extent { width, height: lap.reach.max(label.height) }
    }

    /// `lap` out of the side of `block`, along it and back in.
    fn round(&self, lap: &Lap<'_>, first: i32, block: Rect) -> Loop {
        let (left, top) = (i32::from(block.x), i32::from(block.y));
        let (right, bottom) = (left + i32::from(block.width) - 1, top + i32::from(block.height) - 1);
        let at = |along: i32, away: i32| {
            let (x, y) = if self.beside { (right + away, top + along) } else { (left + along, bottom + away) };
            Point::new(to_cells(x), to_cells(y))
        };
        let (leaves, comes_back) = (first + lap.leaves, first + lap.comes_back);
        let out = (0..=lap.reach).map(|away| at(leaves, away));
        let along = (leaves + 1..=comes_back).map(|along| at(along, lap.reach));
        let back = (1..lap.reach).rev().map(|away| at(comes_back, away));
        let size = label(lap.edge);
        let corner = if self.beside {
            at(leaves + (comes_back - leaves + 1 - size.height) / 2, lap.reach + 2)
        } else {
            at(comes_back + 2, (lap.reach + 1 - size.height).max(1))
        };
        Loop {
            route: Route { cells: out.chain(along).chain(back).collect(), end: at(comes_back, 0) },
            label: (size.width > 0).then(|| Rect::new(corner.x, corner.y, to_cells(size.width), to_cells(size.height))),
        }
    }
}

/// Cells `edge` goes away from the side it leaves and joins, its corners included.
pub(super) fn reach(edge: &Edge, beside: bool) -> i32 {
    let tips = edge.start.tips().len().max(edge.end.tips().len()).max(1);
    i32::try_from(tips).unwrap_or(i32::MAX) + if beside { 2 } else { 1 }
}

/// Cells of the label of `edge`, all its lines.
fn label(edge: &Edge) -> Extent {
    edge.label
        .as_ref()
        .map_or(Extent { width: 0, height: 0 }, |label| Extent { width: i32::from(label.width), height: i32::from(label.height()) })
}

/// Free cells along the side between a loop and the next: a row, two with texts at its ends; side by side, two past
/// its label.
fn gap_after(edge: &Edge, beside: bool) -> i32 {
    let label = label(edge);
    match beside {
        true if edge.start_label.is_some() || edge.end_label.is_some() => 2,
        true => 1,
        false if label.width > 0 => 1 + label.width + 2,
        false => 2,
    }
}

/// Rows of the rules above each compartment of `end`, drawn `own` cells big, from its top.
fn rules(diagram: &Diagram, end: End, own: Extent) -> Vec<i32> {
    let End::Node(index) = end else { return Vec::new() };
    let node = &diagram.nodes[index];
    let Figure::Shape(shape) = node.figure else { return Vec::new() };
    let rect = Rect::new(0, 0, to_cells(own.width), to_cells(own.height));
    shape::rules(rect, shape, &node.label, &node.compartments).map(i32::from).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::graph::measure::rows;
    use crate::graph::{measured, render as drawn};
    use crate::settings::Settings;
    use crate::{class, er, flowchart};

    fn drawing(diagram: &Diagram, width: u16) -> Vec<String> {
        assert_eq!(measured(diagram, width).unwrap().violations, Vec::<String>::new());
        rows(&drawn(diagram, Settings::new(width)).unwrap().canvas).iter().map(|row| row.trim_end().to_owned()).collect()
    }

    fn flowchart_rows(source: &str) -> Vec<String> {
        drawing(&flowchart::read_source(source).unwrap(), 80)
    }

    #[test]
    fn a_loop_goes_round_the_right_side_of_its_node_with_its_label_beside_it() {
        assert_eq!(
            flowchart_rows("flowchart TB\n  A[Polling] -->|retry| A"),
            ["┌─────────┐", "│         ├──┐", "│ Polling │  │ retry", "│         │◄─┘", "└─────────┘",]
        );
    }

    #[test]
    fn a_flow_going_sideways_has_its_loops_under_the_node() {
        assert_eq!(
            flowchart_rows("flowchart LR\n  A[Polling] -->|retry| A\n  A --> B"),
            ["┌─────────┐        ┌───┐", "│ Polling ├───────►│ B │", "└───┬─────┘        └───┘", "    │ ▲", "    └─┘ retry"]
        );
    }

    #[test]
    fn the_loops_of_a_node_follow_one_another_each_with_its_label() {
        assert_eq!(
            flowchart_rows("flowchart TB\n  A[Polling] -->|retry| A\n  A -->|timeout| A"),
            [
                "┌─────────┐",
                "│         ├──┐",
                "│         │  │ retry",
                "│         │◄─┘",
                "│ Polling │",
                "│         ├──┐",
                "│         │  │ timeout",
                "│         │◄─┘",
                "└─────────┘"
            ]
        );
        assert_eq!(
            flowchart_rows("flowchart LR\n  A[Polling] -->|retry| A\n  A -->|timeout| A"),
            ["┌──────────────┐", "│   Polling    │", "└┬──────────┬──┘", " │ ▲        │ ▲", " └─┘ retry  └─┘ timeout"]
        );
    }

    #[test]
    fn a_long_label_of_a_loop_is_cut_into_lines_as_a_node_is() {
        assert_eq!(
            flowchart_rows("flowchart TB\n  A[Retry] -->|Retry after a backoff when the dependency is unavailable| A"),
            [
                "┌───────┐",
                "│       ├──┐ Retry after a backoff when the",
                "│ Retry │  │ dependency is unavailable",
                "│       │◄─┘",
                "└───────┘"
            ]
        );
    }

    #[test]
    fn an_edge_passing_a_loop_goes_round_it_not_between_it_and_its_node() {
        assert_eq!(
            flowchart_rows("flowchart TB\n  A[First step] --> B[Second step] --> C[Last step]\n  B -->|again| B\n  A --> C"),
            [
                "     ┌────────────┐",
                "┌────┤ First step │",
                "│    └────┬───────┘",
                "│         │",
                "│         │",
                "│         ▼",
                "│ ┌─────────────┐",
                "│ │             ├──┐",
                "│ │ Second step │  │ again",
                "│ │             │◄─┘",
                "│ └──────┬──────┘",
                "│        │",
                "└────────┤",
                "         ▼",
                "   ┌───────────┐",
                "   │ Last step │",
                "   └───────────┘"
            ]
        );
    }

    #[test]
    fn a_group_has_its_loops_round_its_frame() {
        assert_eq!(
            flowchart_rows("flowchart TB\n  subgraph Jobs\n    A\n  end\n  Jobs -->|again| Jobs"),
            ["╭─ Jobs ─╮", "│        │", "│ ┌───┐  ├──┐", "│ │ A │  │  │ again", "│ └───┘  │◄─┘", "│        │", "╰────────╯"]
        );
    }

    #[test]
    fn a_loop_keeps_off_the_rules_of_the_compartments() {
        let diagram =
            class::read_source("classDiagram\n  class Node {\n    +parent\n    +find()\n  }\n  Node --> Node : children").unwrap();
        assert_eq!(
            drawing(&diagram, 80),
            ["┌─────────┐", "│  Node   ├──┐", "├─────────┤  │ children", "│ +parent │◄─┘", "├─────────┤", "│ +find() │", "└─────────┘"]
        );
    }

    #[test]
    fn a_loop_goes_far_enough_for_its_crows_feet() {
        let diagram = er::read_source("erDiagram\n  EMPLOYEE |o--o{ EMPLOYEE : manages").unwrap();
        assert_eq!(
            drawing(&diagram, 80),
            ["┌──────────┐", "│          │┼o─┐", "│ EMPLOYEE │   │ manages", "│          │>o─┘", "└──────────┘"]
        );
    }
}
