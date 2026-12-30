//! A grid of rows and columns: each block goes past the side of its neighbour their link names, as mermaid's
//! architecture db turns an edge's sides into places before its layout runs.

use std::cmp::Reverse;
use std::collections::{HashMap, HashSet, VecDeque};

use vt_canvas::Direction;

use super::{Extent, Kept, Offset};
use crate::graph::diagram::Sides;
use crate::graph::route::opposite;

/// A link between two blocks, an edge's or an invisible one's, with the sides it names.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct Link {
    pub(super) from: usize,
    pub(super) to: usize,
    /// The cells from each block's top-left corner to the middle of the node the link joins there.
    pub(super) middles: [Offset; 2],
    pub(super) sides: Sides,
    pub(super) label: Option<Labelled>,
}

/// The label of an edge's link.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct Labelled {
    pub(super) edge: usize,
    pub(super) width: i32,
}

/// Cells kept free between two columns and between two rows.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct Gaps {
    pub(super) columns: i32,
    pub(super) rows: i32,
}

/// Where a link puts its target when its sides put it beside its source.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Sideways {
    /// Beside it, as named.
    Beside,
    /// Under it, the whole grid turned a quarter: every link's sides reflected across the diagonal ([`turned`]), so a
    /// row goes down a column and a column across a row, and its edge routes through the sides turned.
    Turned,
    /// Under it, or above it for a link going left, a link going down or up staying so.
    Stacked,
}

/// Where each block's top-left corner goes, and the room kept for labels.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Placed {
    pub(super) corners: Vec<Offset>,
    pub(super) labels: Vec<Kept>,
    /// Whether the grid was turned a quarter, so its edges route through their sides [`turned`].
    pub(super) turned: bool,
}

impl Placed {
    /// The columns from the first to past the last block or label, the blocks `sizes` wide.
    fn width(&self, sizes: &[Extent]) -> i32 {
        let blocks = self.corners.iter().zip(sizes).map(|(corner, size)| corner.x + size.width);
        blocks.chain(self.labels.iter().map(|label| label.x + label.width)).max().unwrap_or(0)
    }
}

/// `sides` reflected across the diagonal, as a grid turned a quarter draws them: right and down swap, left and up.
pub(super) fn turned(sides: Sides) -> Sides {
    let turned = |side: Direction| match side {
        Direction::Right => Direction::Down,
        Direction::Down => Direction::Right,
        Direction::Left => Direction::Up,
        Direction::Up => Direction::Left,
    };
    Sides { from: turned(sides.from), to: turned(sides.to) }
}

/// The blocks placed as [`placed`] does, beside each other as named when that takes no more than `columns`, else
/// turned a quarter, else stacked when either does; else however takes the fewest columns. Folded or packed, a grid
/// past the width the most of its blocks stand under each other so, and no block widens its line past the longest
/// block on it.
pub(super) fn fitted(sizes: &[Extent], links: &[Link], gaps: Gaps, columns: i32) -> Placed {
    let beside = placed(sizes, links, gaps, Sideways::Beside);
    let mut narrowest = (beside.width(sizes), beside);
    for sideways in [Sideways::Turned, Sideways::Stacked] {
        if narrowest.0 <= columns {
            break;
        }
        let placed = placed(sizes, links, gaps, sideways);
        let width = placed.width(sizes);
        if width < narrowest.0 || width <= columns {
            narrowest = (width, placed);
        }
    }
    narrowest.1
}

/// A place on the grid, or a step from one place to the next.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
struct Place {
    x: i32,
    y: i32,
}

/// Columns a label keeps from the blocks on each side of it: a line cell, and a cell for the arrow or a turn.
const AROUND_LABEL: i32 = 2;

/// Places every block on the grid, then lines up each block with the blocks its links join on its column or its
/// row, and sizes each column and row to the blocks it holds; a label between two blocks side by side widens the gap
/// between their columns.
pub(super) fn placed(sizes: &[Extent], links: &[Link], gaps: Gaps, sideways: Sideways) -> Placed {
    let turned_links: Vec<Link>;
    let links = if sideways == Sideways::Turned {
        turned_links = links.iter().map(|link| Link { sides: turned(link.sides), ..*link }).collect();
        &turned_links
    } else {
        links
    };
    let places = places(sizes.len(), links, sideways);
    let xs = distinct(places.iter().map(|place| place.x));
    let ys = distinct(places.iter().map(|place| place.y));
    let mut column_gaps = vec![gaps.columns; xs.len()];
    for link in links {
        let (from, to) = (places[link.from], places[link.to]);
        let (left, right) = (index(&xs, from.x.min(to.x)), index(&xs, from.x.max(to.x)));
        if let Some(label) = link.label.filter(|_| from.y == to.y && right == left + 1) {
            column_gaps[left] = column_gaps[left].max(label.width + 2 * AROUND_LABEL);
        }
    }
    let on = |along: Along| lined(&places, sizes, links, along, sideways);
    let (on_columns, on_rows) = (on(Along::Columns), on(Along::Rows));
    let columns = Axis::new(xs, &on_columns, &column_gaps);
    let rows = Axis::new(ys, &on_rows, &[gaps.rows]);
    let corners: Vec<Offset> = on_columns.iter().zip(&on_rows).map(|(&x, &y)| Offset { x: columns.start(x), y: rows.start(y) }).collect();
    let grid = Grid { places: &places, corners: &corners, sizes, columns: &columns, rows: &rows };
    let labels = links.iter().filter_map(|link| grid.kept(link)).collect();
    Placed { corners, labels, turned: sideways == Sideways::Turned }
}

/// Each block's place: from the block with the most links, its neighbours past the sides their links name, then
/// theirs, and so on; blocks wanting one place spread across the way they came, in the order of their links, round
/// it. A block no link reaches starts again past all the others.
fn places(blocks: usize, links: &[Link], sideways: Sideways) -> Vec<Place> {
    let links_of = |block: usize| links.iter().filter(|link| link.from == block || link.to == block).count();
    let mut at: Vec<Option<Place>> = vec![None; blocks];
    let mut taken: HashSet<Place> = HashSet::new();
    while let Some(start) = (0..blocks).filter(|&block| at[block].is_none()).max_by_key(|&block| (links_of(block), Reverse(block))) {
        let first = next_start(&taken, sideways);
        at[start] = Some(first);
        taken.insert(first);
        let mut queue = VecDeque::from([start]);
        while let Some(block) = queue.pop_front() {
            let Some(here) = at[block] else { continue };
            for (target, members) in wanted(block, here, links, &at, sideways) {
                let across = across(Place { x: target.x - here.x, y: target.y - here.y });
                let count = i32::try_from(members.len()).unwrap_or(i32::MAX);
                for (offset, member) in (-(count - 1) / 2..).zip(members) {
                    let place = nearest_free(&taken, Place { x: target.x + across.x * offset, y: target.y + across.y * offset }, across);
                    at[member] = Some(place);
                    taken.insert(place);
                    queue.push_back(member);
                }
            }
        }
    }
    at.into_iter().map(|place| place.unwrap_or(Place { x: 0, y: 0 })).collect()
}

/// Where a block no link reaches from those placed starts: right of them all, or under them all when stacked.
fn next_start(taken: &HashSet<Place>, sideways: Sideways) -> Place {
    let (xs, ys) = (taken.iter().map(|place| place.x), taken.iter().map(|place| place.y));
    let corner = match sideways {
        Sideways::Beside => xs.max().map(|x| x + 1).zip(ys.min()),
        Sideways::Turned | Sideways::Stacked => xs.min().zip(ys.max().map(|y| y + 1)),
    };
    corner.map_or(Place { x: 0, y: 0 }, |(x, y)| Place { x, y })
}

/// The neighbours of `block`, at `here`, not placed yet, gathered by the place each wants, in the order of their
/// links.
fn wanted(block: usize, here: Place, links: &[Link], at: &[Option<Place>], sideways: Sideways) -> Vec<(Place, Vec<usize>)> {
    let mut wanted: Vec<(Place, Vec<usize>)> = Vec::new();
    for link in links {
        let (other, step) = match (link.from == block, link.to == block) {
            (true, false) => (link.to, step(link.sides, sideways)),
            (false, true) => (link.from, back(step(link.sides, sideways))),
            _ => continue,
        };
        if at[other].is_some() || wanted.iter().any(|(_, members)| members.contains(&other)) {
            continue;
        }
        let target = Place { x: here.x + step.x, y: here.y + step.y };
        match wanted.iter_mut().find(|(place, _)| *place == target) {
            Some((_, members)) => members.push(other),
            None => wanted.push((target, vec![other])),
        }
    }
    wanted
}

/// Where a link's target goes from its source: past the side it leaves, and before the side it joins; a link
/// leaving and joining sides facing the same way (`R` to `R`) turns back, so its target goes beside its source.
fn step(sides: Sides, sideways: Sideways) -> Place {
    let (out, into) = (unit(sides.from), unit(opposite(sides.to)));
    let step = Place { x: (out.x + into.x).clamp(-1, 1), y: (out.y + into.y).clamp(-1, 1) };
    let step = if step == (Place { x: 0, y: 0 }) { across(out) } else { step };
    match sideways {
        Sideways::Beside | Sideways::Turned => step,
        Sideways::Stacked => Place { x: 0, y: if step.y == 0 { step.x } else { step.y } },
    }
}

fn back(step: Place) -> Place {
    Place { x: -step.x, y: -step.y }
}

fn unit(direction: Direction) -> Place {
    match direction {
        Direction::Up => Place { x: 0, y: -1 },
        Direction::Right => Place { x: 1, y: 0 },
        Direction::Down => Place { x: 0, y: 1 },
        Direction::Left => Place { x: -1, y: 0 },
    }
}

/// The way blocks wanting one place spread: down from a step sideways, right from any other.
fn across(step: Place) -> Place {
    if step.y == 0 { Place { x: 0, y: 1 } } else { Place { x: 1, y: 0 } }
}

/// The free place nearest `target` going `across` it, after it first, then before: one of the first places past as
/// many as are taken is free.
fn nearest_free(taken: &HashSet<Place>, target: Place, across: Place) -> Place {
    (0..=i32::try_from(taken.len()).unwrap_or(i32::MAX))
        .flat_map(|distance| [distance, -distance])
        .map(|offset| Place { x: target.x + across.x * offset, y: target.y + across.y * offset })
        .find(|place| !taken.contains(place))
        .unwrap_or(target)
}

fn distinct(values: impl Iterator<Item = i32>) -> Vec<i32> {
    let mut values: Vec<i32> = values.collect();
    values.sort_unstable();
    values.dedup();
    values
}

/// The place of `value` among `distinct` values, which hold it.
fn index(distinct: &[i32], value: i32) -> usize {
    distinct.partition_point(|&known| known < value)
}

/// Which lines of the grid a block stands on: the columns, along which it moves across, or the rows.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Along {
    Columns,
    Rows,
}

impl Along {
    fn line(self, place: Place) -> i32 {
        self.across(place.x, place.y)
    }

    /// The part of `offset` across its line: `x` on a column, `y` on a row.
    fn offset(self, offset: Offset) -> i32 {
        self.across(offset.x, offset.y)
    }

    /// The part of `extent` across its line: its width on a column, its height on a row.
    fn length(self, extent: Extent) -> i32 {
        self.across(extent.width, extent.height)
    }

    fn across(self, x: i32, y: i32) -> i32 {
        match self {
            Self::Columns => x,
            Self::Rows => y,
        }
    }
}

/// A block on its column, or its row: its first cell from the line's origin, and its length across the line.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct OnLine {
    coordinate: i32,
    offset: i32,
    length: i32,
}

/// Each block on its column, or its row: from the longest, each block a link joins to one already placed on that
/// line stands where the link runs straight, through the middles of the nodes it joins, within the longest block on
/// the line unless the grid stands beside as named; any other is centred.
fn lined(places: &[Place], sizes: &[Extent], links: &[Link], along: Along, sideways: Sideways) -> Vec<OnLine> {
    let length = |block: usize| along.length(sizes[block]);
    let mut longest_on: HashMap<i32, i32> = HashMap::new();
    for (place, &size) in places.iter().zip(sizes) {
        let longest = longest_on.entry(along.line(*place)).or_default();
        *longest = (*longest).max(along.length(size));
    }
    let centred = |length: i32| -(length - 1) / 2;
    let within = |block: usize, offset: i32| match sideways {
        Sideways::Beside => offset,
        Sideways::Turned | Sideways::Stacked => {
            let longest = longest_on.get(&along.line(places[block])).copied().unwrap_or_default();
            offset.clamp(centred(longest), centred(longest) + longest - length(block))
        }
    };
    let on_one_line: Vec<&Link> = links.iter().filter(|link| along.line(places[link.from]) == along.line(places[link.to])).collect();
    let mut offsets: Vec<Option<i32>> = vec![None; sizes.len()];
    let mut longest_first: Vec<usize> = (0..sizes.len()).collect();
    longest_first.sort_by_key(|&block| Reverse(length(block)));
    for root in longest_first {
        if offsets[root].is_some() {
            continue;
        }
        offsets[root] = Some(centred(length(root)));
        let mut queue = VecDeque::from([root]);
        while let Some(block) = queue.pop_front() {
            let offset = offsets[block].unwrap_or_default();
            for link in &on_one_line {
                let (other, middle, other_middle) = match (link.from == block, link.to == block) {
                    (true, false) => (link.to, link.middles[0], link.middles[1]),
                    (false, true) => (link.from, link.middles[1], link.middles[0]),
                    _ => continue,
                };
                if offsets[other].is_none() {
                    offsets[other] = Some(within(other, offset + along.offset(middle) - along.offset(other_middle)));
                    queue.push_back(other);
                }
            }
        }
    }
    let on_line =
        |block: usize| OnLine { coordinate: along.line(places[block]), offset: offsets[block].unwrap_or_default(), length: length(block) };
    (0..sizes.len()).map(on_line).collect()
}

/// The columns, or the rows, of the grid: where each starts, how long it is, and the offset its first cell stands
/// for.
#[derive(Debug, Clone)]
struct Axis {
    coordinates: Vec<i32>,
    starts: Vec<i32>,
    lengths: Vec<i32>,
    origins: Vec<i32>,
}

impl Axis {
    /// Lines as long as what their blocks span, `gaps[index]` after the line `index`, the last gap given standing for
    /// any after it.
    fn new(coordinates: Vec<i32>, blocks: &[OnLine], gaps: &[i32]) -> Self {
        let mut spans = vec![(i32::MAX, i32::MIN); coordinates.len()];
        for block in blocks {
            let (first, end) = &mut spans[index(&coordinates, block.coordinate)];
            (*first, *end) = ((*first).min(block.offset), (*end).max(block.offset + block.length));
        }
        let origins: Vec<i32> = spans.iter().map(|&(first, _)| first).collect();
        let lengths: Vec<i32> = spans.iter().map(|&(first, end)| end - first).collect();
        let gap = |line: usize| gaps.get(line).or(gaps.last()).copied().unwrap_or(0);
        let starts = lengths.iter().enumerate().scan(0, |next, (line, length)| {
            let start = *next;
            *next += length + gap(line);
            Some(start)
        });
        Self { starts: starts.collect(), lengths, origins, coordinates }
    }

    fn line(&self, coordinate: i32) -> usize {
        index(&self.coordinates, coordinate)
    }

    /// The first cell of `block`.
    fn start(&self, block: OnLine) -> i32 {
        let line = self.line(block.coordinate);
        self.starts[line] + block.offset - self.origins[line]
    }

    /// The first cell after the line `line`, and the cells to the next line.
    fn gap_after(&self, line: usize) -> (i32, i32) {
        let end = self.starts[line] + self.lengths[line];
        (end, self.starts.get(line + 1).map_or(0, |next| next - end))
    }
}

/// The blocks placed, for the room kept for labels.
#[derive(Debug, Clone, Copy)]
struct Grid<'a> {
    places: &'a [Place],
    corners: &'a [Offset],
    sizes: &'a [Extent],
    columns: &'a Axis,
    rows: &'a Axis,
}

impl Grid<'_> {
    /// The room for a link's label between two blocks side by side, or one above the other, that it joins on the
    /// sides facing each other: in the middle of the gap, on the line leaving the source.
    fn kept(&self, link: &Link) -> Option<Kept> {
        let Labelled { edge, width } = link.label?;
        let (from, to) = (self.places[link.from], self.places[link.to]);
        let ((column, to_column), (row, to_row)) =
            ((self.columns.line(from.x), self.columns.line(to.x)), (self.rows.line(from.y), self.rows.line(to.y)));
        let (corner, size) = (self.corners[link.from], self.sizes[link.from]);
        let sideways = |side: Direction| matches!(side, Direction::Left | Direction::Right);
        if row == to_row && column.abs_diff(to_column) == 1 && sideways(link.sides.from) && sideways(link.sides.to) {
            let (start, gap) = self.columns.gap_after(column.min(to_column));
            Some(Kept { edge, x: start + (gap - width) / 2, y: corner.y + (size.height - 1) / 2, width, line: None })
        } else if column == to_column && row.abs_diff(to_row) == 1 && !sideways(link.sides.from) && !sideways(link.sides.to) {
            let (start, gap) = self.rows.gap_after(row.min(to_row));
            Some(Kept { edge, x: (corner.x + (size.width - 1) / 2 - (width - 1) / 2).max(0), y: start + gap / 2, width, line: None })
        } else {
            None
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const BOX: Extent = Extent { width: 9, height: 3 };

    fn link(from: usize, to: usize, sides: [Direction; 2]) -> Link {
        Link { from, to, middles: middles([(4, 1), (4, 1)]), sides: Sides { from: sides[0], to: sides[1] }, label: None }
    }

    fn middles(cells: [(i32, i32); 2]) -> [Offset; 2] {
        cells.map(|(x, y)| Offset { x, y })
    }

    fn extent(width: i32, height: i32) -> Extent {
        Extent { width, height }
    }

    fn corners(placed: &Placed) -> Vec<(i32, i32)> {
        placed.corners.iter().map(|corner| (corner.x, corner.y)).collect()
    }

    fn places_of(blocks: usize, links: &[Link]) -> Vec<(i32, i32)> {
        places(blocks, links, Sideways::Beside).into_iter().map(|place| (place.x, place.y)).collect()
    }

    #[test]
    fn turning_sides_a_quarter_swaps_right_with_down_and_left_with_up() {
        let sides = |from, to| Sides { from, to };

        assert_eq!(turned(sides(Direction::Right, Direction::Left)), sides(Direction::Down, Direction::Up));
        assert_eq!(turned(sides(Direction::Up, Direction::Down)), sides(Direction::Left, Direction::Right));
    }

    #[test]
    fn a_grid_turned_a_quarter_puts_a_row_down_a_column_and_a_column_across_a_row() {
        let links = [link(0, 1, [Direction::Right, Direction::Left]), link(0, 2, [Direction::Down, Direction::Up])];

        let placed = placed(&[BOX; 3], &links, Gaps { columns: 4, rows: 3 }, Sideways::Turned);

        assert_eq!(corners(&placed), [(0, 0), (0, 6), (13, 0)]);
        assert!(placed.turned);
    }

    #[test]
    fn a_grid_fitted_stands_beside_as_named_while_that_fits_the_columns() {
        let row = [link(0, 1, [Direction::Right, Direction::Left]), link(1, 2, [Direction::Right, Direction::Left])];

        let fitted = fitted(&[BOX; 3], &row, Gaps { columns: 4, rows: 3 }, 35);

        assert_eq!((corners(&fitted), fitted.turned), (vec![(0, 0), (13, 0), (26, 0)], false));
    }

    #[test]
    fn a_grid_fitted_turns_a_quarter_once_beside_is_wider_than_the_columns() {
        let row = [link(0, 1, [Direction::Right, Direction::Left]), link(1, 2, [Direction::Right, Direction::Left])];

        let fitted = fitted(&[BOX; 3], &row, Gaps { columns: 4, rows: 3 }, 34);

        assert_eq!((corners(&fitted), fitted.turned), (vec![(0, 0), (0, 6), (0, 12)], true));
    }

    #[test]
    fn a_grid_fitted_stacks_its_blocks_when_only_that_fits_the_columns() {
        let right = [Direction::Right, Direction::Left];
        let down = [Direction::Down, Direction::Up];
        let links = [link(0, 1, right), link(1, 2, right), link(0, 3, down), link(3, 4, down)];

        let fitted = fitted(&[BOX; 5], &links, Gaps { columns: 4, rows: 3 }, 22);

        assert_eq!((corners(&fitted), fitted.turned), (vec![(0, 0), (0, 6), (0, 12), (13, 6), (13, 12)], false));
    }

    #[test]
    fn a_link_from_a_right_side_to_a_left_side_puts_its_target_right_of_its_source() {
        assert_eq!(places_of(2, &[link(0, 1, [Direction::Right, Direction::Left])]), [(0, 0), (1, 0)]);
        assert_eq!(places_of(2, &[link(0, 1, [Direction::Up, Direction::Down])]), [(0, 0), (0, -1)]);
    }

    #[test]
    fn a_link_between_sides_across_each_other_puts_its_target_on_the_diagonal() {
        assert_eq!(places_of(2, &[link(0, 1, [Direction::Right, Direction::Up])]), [(0, 0), (1, 1)]);
    }

    #[test]
    fn a_link_between_sides_facing_the_same_way_puts_its_target_beside_its_source() {
        assert_eq!(places_of(2, &[link(0, 1, [Direction::Right, Direction::Right])]), [(0, 0), (0, 1)]);
    }

    #[test]
    fn a_stacked_grid_puts_under_its_source_a_target_it_would_put_beside_it_and_a_block_no_link_reaches_under_all() {
        let links = [link(0, 1, [Direction::Right, Direction::Left]), link(0, 2, [Direction::Left, Direction::Right])];

        let places: Vec<(i32, i32)> = places(4, &links, Sideways::Stacked).into_iter().map(|place| (place.x, place.y)).collect();

        assert_eq!(places, [(0, 0), (0, 1), (0, -1), (0, 2)]);
    }

    #[test]
    fn blocks_wanting_one_place_spread_round_it_in_the_order_of_their_links() {
        let links = [0, 1, 2].map(|source| link(source, 3, [Direction::Down, Direction::Up]));

        assert_eq!(places_of(4, &links), [(-1, -1), (0, -1), (1, -1), (0, 0)]);
    }

    #[test]
    fn a_block_no_link_reaches_starts_right_of_the_others() {
        let links = [link(0, 1, [Direction::Down, Direction::Up])];

        assert_eq!(places_of(3, &links), [(0, 0), (0, 1), (1, 0)]);
    }

    #[test]
    fn a_place_taken_sends_the_block_to_the_nearest_free_one_across_its_way() {
        let links = [
            link(0, 1, [Direction::Right, Direction::Left]),
            link(0, 2, [Direction::Down, Direction::Up]),
            link(2, 3, [Direction::Right, Direction::Down]),
        ];

        assert_eq!(places_of(4, &links), [(0, 0), (1, 0), (0, 1), (2, 0)]);
    }

    #[test]
    fn each_block_is_centred_in_its_column_and_row() {
        let links = [Link { middles: middles([(7, 1), (0, 0)]), ..link(0, 1, [Direction::Down, Direction::Up]) }];

        let placed = placed(&[extent(15, 3), extent(1, 1)], &links, Gaps { columns: 4, rows: 3 }, Sideways::Beside);

        assert_eq!(corners(&placed), [(0, 0), (7, 6)]);
    }

    #[test]
    fn a_block_beside_a_bigger_one_stands_in_line_with_the_node_its_link_joins_there() {
        let into_group = Link { middles: middles([(4, 1), (6, 3)]), ..link(0, 1, [Direction::Right, Direction::Left]) };

        let placed = placed(&[BOX, extent(20, 15)], &[into_group], Gaps { columns: 4, rows: 3 }, Sideways::Beside);

        assert_eq!(corners(&placed), [(0, 2), (13, 0)]);
    }

    #[test]
    fn a_block_under_a_bigger_one_widens_their_column_rather_than_bend_its_link() {
        let between_groups = Link { middles: middles([(29, 6), (6, 2)]), ..link(0, 1, [Direction::Down, Direction::Up]) };

        let placed = placed(&[extent(60, 8), extent(54, 8)], &[between_groups], Gaps { columns: 4, rows: 3 }, Sideways::Beside);

        assert_eq!(corners(&placed), [(0, 0), (23, 11)]);
    }

    #[test]
    fn a_block_under_a_bigger_one_on_a_stacked_grid_stays_within_it() {
        let between_groups = Link { middles: middles([(29, 6), (6, 2)]), ..link(0, 1, [Direction::Down, Direction::Up]) };

        let placed = placed(&[extent(60, 8), extent(54, 8)], &[between_groups], Gaps { columns: 4, rows: 3 }, Sideways::Stacked);

        assert_eq!(corners(&placed), [(0, 0), (6, 11)]);
    }

    #[test]
    fn blocks_a_chain_of_links_joins_on_one_column_all_stand_in_line_with_the_longest() {
        let links = [
            Link { middles: middles([(1, 2), (10, 2)]), ..link(0, 1, [Direction::Down, Direction::Up]) },
            Link { middles: middles([(4, 2), (2, 1)]), ..link(1, 2, [Direction::Down, Direction::Up]) },
        ];

        let placed = placed(&[extent(3, 5), extent(21, 5), extent(5, 3)], &links, Gaps { columns: 4, rows: 3 }, Sideways::Beside);

        assert_eq!(placed.corners.iter().map(|corner| corner.x).collect::<Vec<_>>(), [9, 0, 2]);
    }

    #[test]
    fn a_label_between_two_blocks_side_by_side_widens_their_gap_and_keeps_its_room() {
        let labelled = Link { label: Some(Labelled { edge: 0, width: 10 }), ..link(0, 1, [Direction::Right, Direction::Left]) };

        let placed = placed(&[BOX, BOX], &[labelled], Gaps { columns: 4, rows: 3 }, Sideways::Beside);

        assert_eq!(corners(&placed), [(0, 0), (23, 0)]);
        assert_eq!(placed.labels, [Kept { edge: 0, x: 11, y: 1, width: 10, line: None }]);
    }

    #[test]
    fn a_label_between_two_blocks_one_above_the_other_keeps_the_middle_row_of_their_gap() {
        let labelled = Link { label: Some(Labelled { edge: 0, width: 5 }), ..link(0, 1, [Direction::Down, Direction::Up]) };

        let placed = placed(&[BOX, BOX], &[labelled], Gaps { columns: 4, rows: 3 }, Sideways::Beside);

        assert_eq!(placed.labels, [Kept { edge: 0, x: 2, y: 4, width: 5, line: None }]);
    }
}
