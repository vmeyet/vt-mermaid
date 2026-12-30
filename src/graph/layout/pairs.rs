//! Two edges alone in joining the same two blocks, at least one of them labelled: laid out as one link as wide as both
//! lines, so each runs straight on a line of its own, its label on the outer side.

use std::collections::HashMap;

use vt_canvas::Direction;

use super::acyclic::closing;
use super::layered::{Link, Room, Span};
use super::{Extent, Kept, Offset};
use crate::graph::diagram::{Diagram, End, Figure};
use crate::graph::repeat;

/// Cells across the two lines, a free one between them.
const LINES: i32 = 3;
/// Free cells between a label and its line.
const BESIDE: i32 = 1;
/// Columns of a block both lines leave clear of its corners, and with another edge each side of them.
const LEAST_WIDTH: i32 = LINES + 2;
const LEAST_WIDTH_WITH_OTHERS: i32 = LEAST_WIDTH + 4;

/// A link to lay out and the edges it stands for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct Joining {
    pub(super) link: Link,
    pub(super) edges: Edges,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Edges {
    /// An invisible link.
    None,
    One(usize),
    /// One standing for several without a text, its count beside its line.
    Counted(usize),
    /// On the first line and on the second.
    Pair(usize, usize),
}

/// `joining`, going down or up, with room for the count of its edge right of its line when that is all its label.
pub(super) fn beside_its_count(diagram: &Diagram, joining: Joining) -> Joining {
    let Edges::One(edge) = joining.edges else { return joining };
    if !repeat::shows_only_its_count(&diagram.edges[edge]) {
        return joining;
    }
    let room = Room { span: Span { length: 1, breadth: 1 + beside_the_line(diagram, edge) }, port: 0 };
    Joining { link: Link { label: Some(room), ..joining.link }, edges: Edges::Counted(edge) }
}

/// `own`, the size of `end`, wide enough for the lines of its pairs.
pub(super) fn widened(diagram: &Diagram, end: End, own: Extent) -> Extent {
    let mut joining: HashMap<End, Vec<usize>> = HashMap::new();
    for (index, edge) in diagram.edges.iter().enumerate().filter(|(_, edge)| edge.from != edge.to) {
        if edge.from == end {
            joining.entry(edge.to).or_default().push(index);
        } else if edge.to == end {
            joining.entry(edge.from).or_default().push(index);
        }
    }
    let (pairs, alone): (Vec<&[usize]>, Vec<&[usize]>) = joining.values().map(Vec::as_slice).partition(|edges| is_pair(diagram, edges));
    let least = match (pairs.is_empty(), alone.is_empty()) {
        (true, _) => 0,
        (false, true) => LEAST_WIDTH,
        (false, false) => LEAST_WIDTH_WITH_OTHERS,
    };
    Extent { width: own.width.max(least), ..own }
}

/// `links` going down or up between `blocks` blocks, with those of each pair of edges made one: the way of the edge that
/// closes no cycle, whose line comes first.
pub(super) fn paired(diagram: &Diagram, blocks: usize, links: &[Joining]) -> Vec<Joining> {
    let mut joining: HashMap<[End; 2], Vec<usize>> = HashMap::new();
    for (index, link) in links.iter().enumerate() {
        if let Edges::One(edge) = link.edges {
            joining.entry(ends(diagram, edge)).or_default().push(index);
        }
    }
    let pairs: Vec<[usize; 2]> = joining.into_values().filter_map(|links| <[usize; 2]>::try_from(links).ok()).collect();
    if pairs.is_empty() {
        return links.to_vec();
    }
    let closing = closing(blocks, &links.iter().map(|joining| joining.link).collect::<Vec<_>>());
    let mut paired: Vec<Option<Joining>> = links.iter().copied().map(Some).collect();
    for [first, second] in pairs {
        let [ahead, back] = if closing[first] { [second, first] } else { [first, second] };
        let (Edges::One(down), Edges::One(up)) = (links[ahead].edges, links[back].edges) else { continue };
        if is_pair(diagram, &[down, up]) {
            let link = Link { breadth: LINES, label: Some(room(diagram, down, up)), ..links[ahead].link };
            paired[ahead] = Some(Joining { link, edges: Edges::Pair(down, up) });
            paired[back] = None;
        }
    }
    paired.into_iter().flatten().collect()
}

/// The room each edge of `edges` keeps in the room at `corner` their link kept: its label's, and its line's in a pair.
pub(super) fn kept(diagram: &Diagram, edges: Edges, corner: Offset, link: Link) -> Vec<Kept> {
    let Offset { x, y } = corner;
    match edges {
        Edges::None => Vec::new(),
        Edges::One(edge) => {
            link.label.map(|room| Kept { edge, x, y, width: room.span.breadth.max(room.span.length), line: None }).into_iter().collect()
        }
        Edges::Counted(edge) => vec![Kept { edge, x, y, width: 1 + beside_the_line(diagram, edge), line: Some(x) }],
        Edges::Pair(first, second) => {
            let beside = beside_the_line(diagram, first);
            let last = beside + LINES - 1;
            vec![
                Kept { edge: first, x, y, width: beside + 1, line: Some(x + beside) },
                Kept { edge: second, x: x + last, y, width: 1 + beside_the_line(diagram, second), line: Some(x + last) },
            ]
        }
    }
}

fn ends(diagram: &Diagram, edge: usize) -> [End; 2] {
    let edge = &diagram.edges[edge];
    let mut ends = [edge.from, edge.to];
    ends.sort_unstable();
    ends
}

/// Whether `edges`, all those joining two blocks, are a pair going down or up between blocks that hold two lines.
fn is_pair(diagram: &Diagram, edges: &[usize]) -> bool {
    let &[first, second] = edges else { return false };
    let edges = [&diagram.edges[first], &diagram.edges[second]];
    let holds_two = |end: &End| match *end {
        End::Node(index) => matches!(diagram.nodes[index].figure, Figure::Shape(_)),
        End::Group(_) => true,
    };
    edges.iter().any(|edge| edge.label.is_some())
        && edges.iter().all(|edge| edge.sides.is_none())
        && matches!(diagram.flow_between(edges[0].from, edges[0].to), Direction::Down | Direction::Up)
        && ends(diagram, first).iter().all(holds_two)
}

/// A row for both labels, the free cell between the two lines in line with the blocks.
fn room(diagram: &Diagram, first: usize, second: usize) -> Room {
    let before = beside_the_line(diagram, first);
    Room { span: Span { length: 1, breadth: before + LINES + beside_the_line(diagram, second) }, port: before + LINES / 2 }
}

/// Columns the label of `edge` takes beside its line, the free one between them included.
fn beside_the_line(diagram: &Diagram, edge: usize) -> i32 {
    diagram.edges[edge].label.as_ref().map_or(0, |label| i32::from(label.width) + BESIDE)
}

#[cfg(test)]
mod tests {
    use crate::flowchart;
    use crate::graph::measure::rows;
    use crate::graph::{measured, render as drawn};
    use crate::settings::Settings;

    fn flowchart_rows(source: &str, width: u16) -> Vec<String> {
        let diagram = flowchart::read_source(source).unwrap();
        assert_eq!(measured(&diagram, width).unwrap().violations, Vec::<String>::new());
        rows(&drawn(&diagram, Settings::new(width)).unwrap().canvas).iter().map(|row| row.trim_end().to_owned()).collect()
    }

    #[test]
    fn two_edges_both_ways_run_side_by_side_each_label_on_its_side() {
        assert_eq!(
            flowchart_rows("flowchart TB\n  A[Off] -->|press| B[On]\n  B -->|release| A", 80),
            [
                "    ┌─────┐",
                "    │ Off │",
                "    └─┬───┘",
                "      │ ▲",
                "press │ │ release",
                "      ▼ │",
                "     ┌──┴─┐",
                "     │ On │",
                "     └────┘"
            ]
        );
    }

    #[test]
    fn an_edge_without_a_label_leaves_that_side_of_the_pair_free() {
        assert_eq!(
            flowchart_rows("flowchart TB\n  A[Draft] --> B[Review]\n  B -->|changes requested| A", 80),
            [
                "┌───────┐",
                "│ Draft │",
                "└──┬────┘",
                "   │ ▲",
                "   │ │ changes requested",
                "   ▼ │",
                "┌────┴───┐",
                "│ Review │",
                "└────────┘"
            ]
        );
    }

    #[test]
    fn a_block_grows_so_its_other_edges_leave_beside_the_pair() {
        assert_eq!(
            flowchart_rows("flowchart TB\n  A --> B\n  B -->|back| A\n  A -->|skip| C\n  B --> C", 80),
            [
                "┌───────┐",
                "│   A   │",
                "└──┬───┬┘",
                "   │ ▲ └───┐",
                "   │ │     │",
                "   ▼ back  │",
                "┌────┴──┐  │",
                "│   B   │ skip",
                "└───┬───┘  │",
                "    │      │",
                "    ├──────┘",
                "    ▼",
                "  ┌───┐",
                "  │ C │",
                "  └───┘"
            ]
        );
    }

    #[test]
    fn a_pair_past_a_rank_keeps_both_lines_straight() {
        assert_eq!(
            flowchart_rows("flowchart TB\n  A --> B --> C\n  A -->|there| C\n  C -->|back| A", 80),
            [
                "     ┌───────┐",
                "     │   A   │",
                "     └─┬─┬───┘",
                "  ┌────┘ │ ▲",
                "  │      │ │ back",
                "  ▼  there │",
                "┌───┐    │ │",
                "│ B │    │ │",
                "└─┬─┘    │ │",
                "  └────┐ │ │",
                "       │ │ │",
                "       ▼ ▼ │",
                "    ┌──────┴┐",
                "    │   C   │",
                "    └───────┘"
            ]
        );
    }

    #[test]
    fn three_edges_between_two_blocks_are_no_pair() {
        assert_eq!(
            flowchart_rows("flowchart TB\n  A -->|one| B\n  A -->|two| B\n  B -->|three| A", 80),
            ["   ┌───┐", "   │ A │", "   └┬┬─┘", "    ││▲", "one │││ two", "    ▼▼│ three", "   ┌──┴┐", "   │ B │", "   └───┘"]
        );
    }

    #[test]
    fn a_flow_going_sideways_has_no_pair() {
        assert_eq!(
            flowchart_rows("flowchart LR\n  A[Off] -->|press| B[On]\n  B -->|release| A", 80),
            ["┌─────┐", "│ Off ├─┐          ┌────┐", "└─────┘ └──press──►│ On │", "     ▲             └┬───┘", "     └───release────┘"]
        );
    }
}
