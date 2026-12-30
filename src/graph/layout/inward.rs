//! Labelled edges between a group and something it holds: right of the group's frame, the room its block keeps for the
//! line of each and its label.

use vt_canvas::Rect;

use super::loops::{self, Looped};
use super::{Extent, to_cells};
use crate::graph::diagram::{Diagram, Edge, End};

/// The room an edge keeps outside the frame: its label's, whose first column is the edge's line.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct Kept {
    pub(super) edge: usize,
    pub(super) label: Rect,
    pub(super) line: u16,
}

/// The same, in columns from the frame's left side.
struct Columns {
    edge: usize,
    inner: End,
    line: i32,
    width: i32,
}

/// `size`, that of `end` with its loops, with room for its inward edges.
pub(super) fn sized(diagram: &Diagram, end: End, size: Looped) -> Looped {
    let End::Group(group) = end else { return size };
    let width = columns(diagram, group, size.with_loops.width).last().map_or(size.with_loops.width, |room| room.line + room.width);
    Looped { with_loops: Extent { width, ..size.with_loops }, ..size }
}

/// The room of every inward edge, its label on the row over the middle of what the group holds.
pub(super) fn kept(diagram: &Diagram, rect: impl Fn(End) -> Rect) -> Vec<Kept> {
    let of_group = |group: usize| {
        let frame = rect(End::Group(group));
        let own = Extent { width: i32::from(frame.width), height: i32::from(frame.height) };
        let taken = loops::sized(diagram, End::Group(group), own).with_loops.width;
        let columns = columns(diagram, group, taken).into_iter();
        columns
            .map(|room| {
                let (line, inner) = (frame.x + to_cells(room.line), rect(room.inner));
                let row = inner.y + (inner.height - 1) / 2 - 1;
                Kept { edge: room.edge, label: Rect::new(line, row, to_cells(room.width), 1), line }
            })
            .collect::<Vec<_>>()
    };
    (0..diagram.groups.len()).flat_map(of_group).collect()
}

/// The columns of each inward edge of `group`, one's right of the other's, past the `taken` ones.
fn columns(diagram: &Diagram, group: usize, taken: i32) -> Vec<Columns> {
    let mut taken = taken;
    let mut rooms = Vec::new();
    for (index, edge) in diagram.edges.iter().enumerate() {
        let Some(inner) = held_end(diagram, group, edge).filter(|_| edge.sides.is_none()) else { continue };
        let Some(label) = &edge.label else { continue };
        let (line, width) = (taken - 1 + loops::reach(edge, true), 2 + i32::from(label.width));
        rooms.push(Columns { edge: index, inner, line, width });
        taken = line + width;
    }
    rooms
}

/// The end of `edge` that `group` holds, its other end being `group` itself.
fn held_end(diagram: &Diagram, group: usize, edge: &Edge) -> Option<End> {
    let inner = match (edge.from, edge.to) {
        (End::Group(outer), inner) | (inner, End::Group(outer)) if outer == group => inner,
        _ => return None,
    };
    diagram.holds(group, inner).then_some(inner)
}

#[cfg(test)]
mod tests {
    use crate::flowchart;
    use crate::graph::measure::rows;
    use crate::graph::{measured, render as drawn};
    use crate::settings::Settings;

    fn flowchart_rows(source: &str) -> Vec<String> {
        let diagram = flowchart::read_source(source).unwrap();
        assert_eq!(measured(&diagram, 80).unwrap().violations, Vec::<String>::new());
        rows(&drawn(&diagram, Settings::new(80)).unwrap().canvas).iter().map(|row| row.trim_end().to_owned()).collect()
    }

    #[test]
    fn an_edge_from_a_group_to_a_node_it_holds_goes_round_outside_with_its_label() {
        assert_eq!(
            flowchart_rows("flowchart TB\n  subgraph Sub\n    In\n  end\n  Sub -->|starts| In"),
            ["╭─ Sub ──╮", "│        ├──┐", "│ ┌────┐ │  │ starts", "│ │ In │◄┼──┘", "│ └────┘ │", "│        │", "╰────────╯"]
        );
    }

    #[test]
    fn two_inward_edges_of_a_group_each_keep_their_label() {
        assert_eq!(
            flowchart_rows("flowchart TB\n  subgraph Sub\n    A --> B\n  end\n  Sub -->|starts| A\n  B -->|ends| Sub"),
            [
                "╭─ Sub ─╮",
                "│       ├──┐",
                "│ ┌───┐ │  │ starts",
                "│ │ A │◄┼──┘",
                "│ └─┬─┘ │",
                "│   │   │",
                "│   │   │",
                "│   ▼   │◄───────────┐",
                "│ ┌───┐ │            │ ends",
                "│ │ B ├─┼────────────┘",
                "│ └───┘ │",
                "│       │",
                "╰───────╯"
            ]
        );
    }

    #[test]
    fn a_neighbour_stands_clear_of_the_label_of_an_inward_edge() {
        assert_eq!(
            flowchart_rows("flowchart TB\n  subgraph Sub\n    In\n  end\n  Sub -->|starts| In\n  Next"),
            [
                "╭─ Sub ──╮              ┌──────┐",
                "│        ├──┐           │ Next │",
                "│ ┌────┐ │  │ starts    └──────┘",
                "│ │ In │◄┼──┘",
                "│ └────┘ │",
                "│        │",
                "╰────────╯"
            ]
        );
    }

    #[test]
    fn an_inward_edge_finds_a_way_where_the_loop_of_its_group_stands() {
        assert_eq!(
            flowchart_rows("flowchart TB\n  subgraph Sub\n    In\n  end\n  Sub -->|starts| In\n  Sub -->|again| Sub"),
            [
                "╭─ Sub ──╮",
                "│        ├───────────┐",
                "│ ┌────┐ ├──┐        │ starts",
                "│ │ In │ │  │ again  │",
                "│ └────┘ │◄─┘        │",
                "│     ▲  │           │",
                "╰─────┼──╯           │",
                "      └──────────────┘"
            ]
        );
    }
}
