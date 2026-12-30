//! Where the source puts each block: the grid each container fills row after row, as mermaid 12.4.1's block layout
//! (`calculateBlockPosition`) places them, each column as wide as its widest block.

use std::ops::Range;

use vt_canvas::{Direction, Rect, Shape};

use super::diagram::{Content, Grid};
use crate::graph::diagram::{Diagram, End, Figure};
use crate::graph::shape::{self, Size};
use crate::graph::{Extent, Fit, GROUP_PADDING, MARGIN, Placement, frame_padding, framed_width, tips, to_cells};

/// Rows between two rows of blocks: room for an edge to turn and for its arrow; 1 when no edge is drawn.
const ROW_GAP: i32 = 3;
/// Columns between two columns of blocks, loose then tight.
const COLUMN_GAP: i32 = 4;
const TIGHT_COLUMN_GAP: i32 = 2;
/// Cells an edge's label needs between two blocks besides its own: a line cell each side of it and an arrow.
const LABEL_ROOM: i32 = 3;
/// Cells between a tight frame and what it holds.
const TIGHT_PADDING: i32 = 1;
/// A column or a row holding only spaces in a grid holding nothing else: as much as a block of one character.
const EMPTY: Extent = Extent { width: 5, height: 3 };

/// Cells between blocks, and between a frame and what it holds.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Spacing {
    column: i32,
    row: i32,
    /// Columns each side of a frame's grid, and rows above and below it.
    padding: Extent,
    /// Cells an edge's label takes between two blocks besides its own columns: its line each side, its tips.
    label_room: i32,
}

impl Spacing {
    /// Gaps with room for the tips of an edge at both ends and a cell between them; frames keep room as a graph's do.
    /// Without edges, rows stand a row apart and a frame holds its grid right under its top, so nothing is left blank
    /// for an edge to turn in.
    fn of(diagram: &Diagram, fit: Fit) -> Self {
        let tips = tips(diagram);
        let (column, padding) = if fit == Fit::Loose { (COLUMN_GAP, GROUP_PADDING) } else { (TIGHT_COLUMN_GAP, TIGHT_PADDING) };
        let (frame, edged) = (frame_padding(diagram, padding), !diagram.edges.is_empty());
        let row = if edged { ROW_GAP.max(tips.both + 1) } else { 1 };
        let padding = Extent { width: frame, height: if edged { frame } else { 1 } };
        Self { column: column.max(tips.both + 1), row, padding, label_room: LABEL_ROOM + tips.both }
    }
}

/// Where a cell lies in its grid: its column, its row, and the columns it spans once clamped to what is left of the
/// row.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Spot {
    column: usize,
    row: usize,
    span: usize,
}

/// A grid sized: its columns and rows, and its cells where they lie.
#[derive(Debug, Clone)]
struct Measured {
    columns: Track,
    rows: Track,
    cells: Vec<(Spot, Sized)>,
}

impl Extent {
    /// Grown by `by` each side, its width left and right, its height above and below.
    fn grown(self, by: Self) -> Self {
        Self { width: self.width + 2 * by.width, height: self.height + 2 * by.height }
    }

    fn shrunk(self, by: Self) -> Self {
        self.grown(Self { width: -by.width, height: -by.height })
    }
}

impl Measured {
    fn size(&self) -> Extent {
        Extent { width: self.columns.length(), height: self.rows.length() }
    }
}

#[derive(Debug, Clone)]
enum Sized {
    Node {
        index: usize,
        size: Extent,
        /// Whether it grows to fill the columns it spans, else keeps its width in their middle.
        stretches: bool,
    },
    Group {
        index: usize,
        size: Extent,
        inner: Measured,
    },
    Space,
}

impl Sized {
    fn size(&self) -> Option<Extent> {
        match self {
            Self::Node { size, .. } | Self::Group { size, .. } => Some(*size),
            Self::Space => None,
        }
    }

    fn end(&self) -> Option<End> {
        match self {
            Self::Node { index, .. } => Some(End::Node(*index)),
            Self::Group { index, .. } => Some(End::Group(*index)),
            Self::Space => None,
        }
    }
}

/// Sizes laid one after the other with a gap between each two: a grid's columns or rows.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Track {
    sizes: Vec<i32>,
    /// The gap after each size but the last.
    gaps: Vec<i32>,
}

impl Track {
    fn length(&self) -> i32 {
        self.spanned(0..self.sizes.len())
    }

    /// Cells from the start of the first size of `range` to the end of its last, the gaps between them included.
    fn spanned(&self, range: Range<usize>) -> i32 {
        let gaps = range.start..range.end.saturating_sub(1).max(range.start);
        self.sizes[range].iter().sum::<i32>() + self.gaps[gaps].iter().sum::<i32>()
    }

    /// Where each size starts, the first at `origin`.
    fn starts(&self, origin: i32) -> Vec<i32> {
        let after = self.gaps.iter().copied().chain([0]);
        self.sizes
            .iter()
            .zip(after)
            .scan(origin, |next, (size, gap)| {
                let start = *next;
                *next += size + gap;
                Some(start)
            })
            .collect()
    }

    /// The sizes of `range` grown by `extra` in all, shared out evenly, the first ones taking what is left over;
    /// none when `extra` is not positive.
    fn grown(&self, range: Range<usize>, extra: i32) -> Self {
        let count = i32::try_from(range.len()).unwrap_or(i32::MAX).max(1);
        let extra = extra.max(0);
        let shares = (0..count).map(|place| extra / count + i32::from(place < extra % count));
        let mut sizes = self.sizes.clone();
        for (size, share) in sizes[range].iter_mut().zip(shares) {
            *size += share;
        }
        Self { sizes, gaps: self.gaps.clone() }
    }
}

/// Lays `grid`, holding the blocks of `diagram`, out in cells, as roomy as `fit` says.
pub(super) fn place(grid: &Grid, diagram: &Diagram, fit: Fit) -> Placement {
    let spacing = Spacing::of(diagram, fit);
    let measured = measured(grid, diagram, spacing);
    let (margin, size) = (i32::from(MARGIN), measured.size());
    let mut placement = Placement {
        nodes: vec![Rect::new(0, 0, 0, 0); diagram.nodes.len()],
        groups: vec![Rect::new(0, 0, 0, 0); diagram.groups.len()],
        labels: vec![None; diagram.edges.len()],
        lines: vec![None; diagram.edges.len()],
        loops: vec![None; diagram.edges.len()],
        sides: diagram.edges.iter().map(|edge| edge.sides).collect(),
        shares_ways: false,
        dividers: Vec::new(),
        size: Size { width: to_cells(size.width + 2 * margin), height: to_cells(size.height + 2 * margin) },
        steps: 0,
    };
    for (item, rect) in rects(&measured, Area { x: margin, y: margin, size }, spacing.padding) {
        match item {
            End::Node(index) => placement.nodes[index] = rect,
            End::Group(index) => placement.groups[index] = rect,
        }
    }
    placement
}

/// Where each cell of `grid` lies: row after row of its columns, a block wider than what is left of its row
/// clamped to it; without columns, all on one row.
fn spots(grid: &Grid) -> Vec<Spot> {
    let columns = grid.columns.filter(|&columns| columns > 0).unwrap_or(usize::MAX);
    grid.cells
        .iter()
        .scan(0, |position: &mut usize, cell| {
            let column = *position % columns;
            let spot = Spot { column, row: *position / columns, span: cell.width.max(1).min(columns - column) };
            *position += spot.span;
            Some(spot)
        })
        .collect()
}

fn measured(grid: &Grid, diagram: &Diagram, spacing: Spacing) -> Measured {
    let cells: Vec<(Spot, Sized)> =
        spots(grid).into_iter().zip(&grid.cells).map(|(spot, cell)| (spot, sized(&cell.content, diagram, spacing))).collect();
    let columns = widths(&cells, column_gaps(&cells, diagram, spacing));
    let rows = heights(&cells, spacing.row);
    Measured { columns, rows, cells }
}

/// A block at its own size; a composite as large as its grid inside its frame, and as wide as its title.
fn sized(content: &Content, diagram: &Diagram, spacing: Spacing) -> Sized {
    match content {
        Content::Node(index) => {
            let node = &diagram.nodes[*index];
            let size = shape::size(node.figure, &node.label, &node.compartments, Direction::Down);
            let size = Extent { width: i32::from(size.width), height: i32::from(size.height) };
            Sized::Node { index: *index, size, stretches: stretches(node.figure) }
        }
        Content::Group { index, grid } => {
            let inner = measured(grid, diagram, spacing);
            let content = inner.size();
            let width = framed_width(content.width, spacing.padding.width, &diagram.groups[*index].title);
            Sized::Group { index: *index, size: Extent { width, ..content.grown(spacing.padding) }, inner }
        }
        Content::Space => Sized::Space,
    }
}

/// Whether a block grows to fill the columns it spans, as mermaid's do: a circle or a diamond keeps its width, so it
/// does not read long, and a block arrow grows only along the way it points.
fn stretches(figure: Figure) -> bool {
    match figure {
        Figure::Shape(shape) => !matches!(shape, Shape::Circle | Shape::DoubleCircle | Shape::Diamond),
        Figure::Pointing(ways) => ways.left || ways.right,
        Figure::Symbol(_) | Figure::Junction | Figure::Bar { .. } => false,
    }
}

/// The gap after each column but the last, as wide as `spacing` says, or wide enough for the label of an edge between
/// two blocks side by side on a row.
fn column_gaps(cells: &[(Spot, Sized)], diagram: &Diagram, spacing: Spacing) -> Vec<i32> {
    let count = cells.iter().map(|(spot, _)| spot.column + spot.span).max().unwrap_or(0);
    let spot = |end: End| cells.iter().find_map(|(spot, sized)| (sized.end() == Some(end)).then_some(*spot));
    let mut gaps = vec![spacing.column; count.saturating_sub(1)];
    for edge in diagram.edges.iter().filter(|edge| edge.label.is_some()) {
        let (Some(label), Some(from), Some(to)) = (&edge.label, spot(edge.from), spot(edge.to)) else { continue };
        let (left, right) = if from.column < to.column { (from, to) } else { (to, from) };
        if left.row == right.row && left.column + left.span == right.column {
            let between = &mut gaps[left.column + left.span - 1];
            *between = (*between).max(i32::from(label.width) + spacing.label_room);
        }
    }
    gaps
}

/// Each column as wide as the widest block it holds alone, a column holding only spaces as the narrowest block;
/// then each block spanning columns shares what it lacks among them, the narrowest spans first.
fn widths(cells: &[(Spot, Sized)], gaps: Vec<i32>) -> Track {
    let blocks = || cells.iter().filter_map(|(spot, sized)| Some((*spot, sized.size()?.width)));
    let narrowest = blocks().map(|(_, width)| width).min().unwrap_or(EMPTY.width);
    let mut sizes = vec![0; gaps.len() + 1];
    for (spot, sized) in cells.iter().filter(|(spot, _)| spot.span == 1) {
        sizes[spot.column] = sizes[spot.column].max(sized.size().map_or(narrowest, |size| size.width));
    }
    let mut spanning: Vec<(Spot, i32)> = blocks().filter(|(spot, _)| spot.span > 1).collect();
    spanning.sort_by_key(|(spot, _)| spot.span);
    spanning.into_iter().fold(Track { sizes, gaps }, |track, (spot, width)| {
        let spanned = spot.column..spot.column + spot.span;
        let lacking = width - track.spanned(spanned.clone());
        track.grown(spanned, lacking)
    })
}

/// Each row as tall as its tallest block, `gap` apart; a row holding only spaces as the shortest block.
fn heights(cells: &[(Spot, Sized)], gap: i32) -> Track {
    let count = cells.iter().map(|(spot, _)| spot.row + 1).max().unwrap_or(0);
    let shortest = cells.iter().filter_map(|(_, sized)| Some(sized.size()?.height)).min().unwrap_or(EMPTY.height);
    let mut sizes = vec![0; count];
    for (spot, sized) in cells {
        sizes[spot.row] = sizes[spot.row].max(sized.size().map_or(shortest, |size| size.height));
    }
    Track { sizes, gaps: vec![gap; count.saturating_sub(1)] }
}

/// Cells a grid is laid on, at least as large as it measures.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Area {
    x: i32,
    y: i32,
    size: Extent,
}

/// Every block of `measured` laid on `area`: its columns and rows grown evenly to fill it, a block as wide as the
/// columns it spans if it stretches, in the middle of its columns and its row, a composite filling its cell, its own
/// grid `padding` inside its frame.
fn rects(measured: &Measured, area: Area, padding: Extent) -> Vec<(End, Rect)> {
    let size = measured.size();
    let columns = measured.columns.grown(0..measured.columns.sizes.len(), area.size.width - size.width);
    let rows = measured.rows.grown(0..measured.rows.sizes.len(), area.size.height - size.height);
    let (lefts, tops) = (columns.starts(area.x), rows.starts(area.y));
    let mut rects = Vec::new();
    for (spot, sized) in &measured.cells {
        let (x, y) = (lefts[spot.column], tops[spot.row]);
        let (width, height) = (columns.spanned(spot.column..spot.column + spot.span), rows.sizes[spot.row]);
        match sized {
            Sized::Node { index, size, stretches } => {
                let own = if *stretches { width } else { size.width };
                rects.push((End::Node(*index), rect(x + (width - own) / 2, y + (height - size.height) / 2, own, size.height)));
            }
            Sized::Group { index, inner, .. } => {
                rects.push((End::Group(*index), rect(x, y, width, height)));
                let inside = Area { x: x + padding.width, y: y + padding.height, size: Extent { width, height }.shrunk(padding) };
                rects.extend(self::rects(inner, inside, padding));
            }
            Sized::Space => {}
        }
    }
    rects
}

fn rect(x: i32, y: i32, width: i32, height: i32) -> Rect {
    Rect::new(to_cells(x), to_cells(y), to_cells(width), to_cells(height))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::block::diagram::{Cell, graph};
    use crate::block::parse::{Limits, parse};

    fn placed(source: &str, fit: Fit) -> (Diagram, Placement) {
        let (diagram, grid) = graph(&parse(source, Limits::DRAWN).unwrap());
        let placement = place(&grid, &diagram, fit);
        (diagram, placement)
    }

    fn node(diagram: &Diagram, placement: &Placement, id: &str) -> Rect {
        placement.nodes[diagram.nodes.iter().position(|node| node.id == id).unwrap()]
    }

    fn grid(columns: Option<usize>, widths: &[usize]) -> Grid {
        Grid { columns, cells: widths.iter().map(|&width| Cell { width, content: Content::Space }).collect() }
    }

    fn at(column: usize, row: usize, span: usize) -> Spot {
        Spot { column, row, span }
    }

    #[test]
    fn blocks_fill_the_columns_row_after_row_a_wider_one_clamped_to_what_is_left_of_its_row() {
        assert_eq!(spots(&grid(Some(3), &[1, 2, 3, 1])), [at(0, 0, 1), at(1, 0, 2), at(0, 1, 3), at(0, 2, 1)]);
        assert_eq!(spots(&grid(Some(3), &[2, 2])), [at(0, 0, 2), at(2, 0, 1)]);
    }

    #[test]
    fn without_columns_or_with_0_every_block_stands_on_one_row() {
        let one_row = [at(0, 0, 1), at(1, 0, 2), at(3, 0, 1)];

        assert_eq!(spots(&grid(None, &[1, 2, 1])), one_row);
        assert_eq!(spots(&grid(Some(0), &[1, 2, 1])), one_row);
    }

    #[test]
    fn each_column_is_as_wide_as_its_widest_block_and_every_block_fills_its_columns() {
        let (diagram, placement) = placed("block\n  columns 2\n  a[\"A wide one\"] b\n  c d[\"Wider still\"]", Fit::Loose);

        let [a, b, c, d] = ["a", "b", "c", "d"].map(|id| node(&diagram, &placement, id));
        assert_eq!((a.x, a.width, c.x, c.width), (3, 14, 3, 14));
        assert_eq!((b.x, b.width, d.x, d.width), (21, 15, 21, 15));
        assert_eq!(c.y, a.y + 3 + 1);
    }

    #[test]
    fn a_block_spanning_columns_shares_what_it_lacks_among_them_the_first_taking_the_odd_cell() {
        let (diagram, placement) = placed("block\n  columns 2\n  a b\n  c[\"A label wider than both\"]:2", Fit::Loose);

        let [a, b, c] = ["a", "b", "c"].map(|id| node(&diagram, &placement, id));
        assert_eq!((c.x, c.width), (a.x, b.x + b.width - a.x));
        assert_eq!((a.width, b.width), (12, 11));
    }

    #[test]
    fn a_column_holding_only_spaces_is_as_wide_as_the_narrowest_block() {
        let (diagram, placement) = placed("block\n  a space b[\"Wider\"]", Fit::Loose);

        let [a, b] = ["a", "b"].map(|id| node(&diagram, &placement, id));
        assert_eq!(b.x - (a.x + a.width), 4 + a.width + 4);
    }

    #[test]
    fn rows_stand_apart_for_edges_only_when_the_diagram_has_any() {
        let gap = |source: &str| {
            let (diagram, placement) = placed(source, Fit::Loose);
            let (a, b) = (node(&diagram, &placement, "a"), node(&diagram, &placement, "b"));
            b.y - (a.y + a.height)
        };

        assert_eq!((gap("block\n  columns 1\n  a b"), gap("block\n  columns 1\n  a b\n  a --> b")), (1, 3));
    }

    #[test]
    fn the_gap_between_two_blocks_side_by_side_holds_the_label_of_an_edge_between_them() {
        let (diagram, placement) = placed("block\n  a -- \"a long label\" --> b", Fit::Loose);

        let (a, b) = (node(&diagram, &placement, "a"), node(&diagram, &placement, "b"));
        assert_eq!(i32::from(b.x - (a.x + a.width)), 12 + LABEL_ROOM);
    }

    #[test]
    fn a_composite_frames_its_own_grid_and_fills_its_cell() {
        let (diagram, placement) = placed("block\n  columns 1\n  a[\"A wide block on top\"]\n  block:g\n    b c\n  end", Fit::Loose);

        let (a, frame, b) = (node(&diagram, &placement, "a"), placement.groups[0], node(&diagram, &placement, "b"));
        assert_eq!((frame.x, frame.width), (a.x, a.width));
        assert_eq!(b.x, frame.x + 2);
    }

    #[test]
    fn a_frame_keeps_a_row_above_its_grid_only_when_the_diagram_has_edges() {
        let row_above = |source: &str| {
            let (diagram, placement) = placed(source, Fit::Loose);
            node(&diagram, &placement, "b").y - placement.groups[0].y
        };

        let alone = "block\n  columns 1\n  a\n  block:g\n    b\n  end";
        assert_eq!((row_above(alone), row_above(&format!("{alone}\n  a --> b"))), (1, 2));
    }

    #[test]
    fn a_circle_a_diamond_and_an_arrow_pointing_up_keep_their_width_in_the_middle_of_their_columns() {
        let source = "block\n  columns 1\n  wide[\"A wide block on top\"]\n  plain[\"b\"]\n  circle((\"c\"))\n  diamond{\"d\"}\n  up<[\"u\"]>(up)\n  across<[\"x\"]>(x)";
        let (diagram, placement) = placed(source, Fit::Loose);

        let [wide, plain, circle, diamond, up, across] =
            ["wide", "plain", "circle", "diamond", "up", "across"].map(|id| node(&diagram, &placement, id));
        let centre = |rect: Rect| 2 * rect.x + rect.width;
        assert_eq!([plain.width, across.width], [wide.width; 2]);
        assert!([circle, diamond, up].iter().all(|rect| rect.width < wide.width && centre(*rect).abs_diff(centre(wide)) <= 1));
    }

    #[test]
    fn a_tight_fit_stands_columns_and_frames_closer() {
        let source = "block\n  block:g\n    a b\n  end";

        let gaps = |fit: Fit| {
            let (diagram, placement) = placed(source, fit);
            let (a, b) = (node(&diagram, &placement, "a"), node(&diagram, &placement, "b"));
            (b.x - (a.x + a.width), a.x - placement.groups[0].x)
        };

        assert_eq!([Fit::Loose, Fit::Tight].map(gaps), [(4, 2), (2, 1)]);
    }
}
