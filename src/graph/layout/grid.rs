//! A grid of rows and columns: each block goes past the side of its neighbour their link names, as mermaid's
//! architecture db turns an edge's sides into places before its layout runs.

use std::cmp::{Ordering, Reverse};
use std::collections::{HashSet, VecDeque};

use vt_canvas::Direction;

use super::Kept;
use crate::graph::diagram::Sides;
use crate::graph::route::opposite;

/// A link between two blocks, with the sides its edge names.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct Link {
    pub(super) from: usize,
    pub(super) to: usize,
    /// The cells from each block's top-left corner to the middle of the node the link joins there.
    pub(super) middles: [(i32, i32); 2],
    pub(super) sides: Sides,
    pub(super) edge: usize,
    /// Its label's columns, when it has one.
    pub(super) label: Option<i32>,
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
    /// Under it, or above it for a link going left, so the grid takes fewer columns.
    Stacked,
}

/// Where each block's top-left corner goes, and the room kept for labels.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Placed {
    pub(super) corners: Vec<(i32, i32)>,
    pub(super) labels: Vec<Kept>,
}

/// A place on the grid, or a step from one place to the next.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
struct Place {
    x: i32,
    y: i32,
}

/// Columns a label keeps from the blocks on each side of it: a line cell, and a cell for the arrow or a turn.
const AROUND_LABEL: i32 = 2;

/// Places every block on the grid, then sizes each column and row to its widest and tallest block, every block
/// centred in its cell; a label between two blocks side by side widens the gap between their columns.
pub(super) fn placed(sizes: &[(i32, i32)], links: &[Link], gaps: Gaps, sideways: Sideways) -> Placed {
    let places = places(sizes.len(), links, sideways);
    let xs = distinct(places.iter().map(|place| place.x));
    let ys = distinct(places.iter().map(|place| place.y));
    let mut column_gaps = vec![gaps.columns; xs.len()];
    for link in links {
        let (from, to) = (places[link.from], places[link.to]);
        let (left, right) = (index(&xs, from.x.min(to.x)), index(&xs, from.x.max(to.x)));
        if let Some(label) = link.label.filter(|_| from.y == to.y && right == left + 1) {
            column_gaps[left] = column_gaps[left].max(label + 2 * AROUND_LABEL);
        }
    }
    let columns = Axis::new(xs, &places.iter().zip(sizes).map(|(place, size)| (place.x, size.0)).collect::<Vec<_>>(), &column_gaps);
    let rows = Axis::new(ys, &places.iter().zip(sizes).map(|(place, size)| (place.y, size.1)).collect::<Vec<_>>(), &[gaps.rows]);
    let centred: Vec<(i32, i32)> =
        places.iter().zip(sizes).map(|(place, &(width, height))| (columns.start(place.x, width), rows.start(place.y, height))).collect();
    let centred = Grid { places: &places, corners: &centred, sizes, columns: &columns, rows: &rows };
    let corners = centred.straightened(links);
    let grid = Grid { corners: &corners, ..centred };
    let labels = links.iter().filter_map(|link| grid.kept(link)).collect();
    Placed { corners, labels }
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
        Sideways::Stacked => xs.min().zip(ys.max().map(|y| y + 1)),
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
        Sideways::Beside => step,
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

/// The columns, or the rows, of the grid: where each starts and how long it is.
#[derive(Debug, Clone)]
struct Axis {
    coordinates: Vec<i32>,
    starts: Vec<i32>,
    lengths: Vec<i32>,
}

impl Axis {
    /// Lines as long as the longest block on each, `gaps[index]` after the line `index`, the last gap given standing
    /// for any after it.
    fn new(coordinates: Vec<i32>, blocks: &[(i32, i32)], gaps: &[i32]) -> Self {
        let mut lengths = vec![0; coordinates.len()];
        for &(coordinate, length) in blocks {
            let line = index(&coordinates, coordinate);
            lengths[line] = lengths[line].max(length);
        }
        let gap = |line: usize| gaps.get(line).or(gaps.last()).copied().unwrap_or(0);
        let starts = lengths.iter().enumerate().scan(0, |next, (line, length)| {
            let start = *next;
            *next += length + gap(line);
            Some(start)
        });
        Self { starts: starts.collect(), lengths, coordinates }
    }

    fn line(&self, coordinate: i32) -> usize {
        index(&self.coordinates, coordinate)
    }

    /// The first cell of a block `length` long on the line at `coordinate`, its middle on the line's middle.
    fn start(&self, coordinate: i32, length: i32) -> i32 {
        let line = self.line(coordinate);
        self.starts[line] + (self.lengths[line] - 1) / 2 - (length - 1) / 2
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
    corners: &'a [(i32, i32)],
    sizes: &'a [(i32, i32)],
    columns: &'a Axis,
    rows: &'a Axis,
}

impl Grid<'_> {
    /// The corners with each block smaller than its cell moved along it so that the first link joining it to a
    /// bigger block on its row, or its column, runs straight: in line with the middle of the node it joins there,
    /// as far as the cell allows.
    fn straightened(&self, links: &[Link]) -> Vec<(i32, i32)> {
        let mut corners = self.corners.to_vec();
        let mut moved = vec![false; corners.len()];
        for link in links {
            let (from, to) = (self.places[link.from], self.places[link.to]);
            let (axis, sideways) = match (from.y == to.y, from.x == to.x) {
                (true, false) => (self.rows, true),
                (false, true) => (self.columns, false),
                _ => continue,
            };
            let along = |(x, y): (i32, i32)| if sideways { y } else { x };
            let ends = [(link.from, link.middles[0]), (link.to, link.middles[1])];
            let [(small, small_middle), (big, big_middle)] = match along(self.sizes[link.from]).cmp(&along(self.sizes[link.to])) {
                Ordering::Less => ends,
                Ordering::Greater => [ends[1], ends[0]],
                Ordering::Equal => continue,
            };
            if moved[small] {
                continue;
            }
            let line = along(corners[big]) + along(big_middle);
            let cell = axis.line(along((self.places[small].x, self.places[small].y)));
            let last = axis.starts[cell] + axis.lengths[cell] - along(self.sizes[small]);
            let start = (line - along(small_middle)).clamp(axis.starts[cell], last);
            corners[small] = if sideways { (corners[small].0, start) } else { (start, corners[small].1) };
            moved[small] = true;
        }
        corners
    }

    /// The room for a link's label between two blocks side by side, or one above the other, that it joins on the
    /// sides facing each other: in the middle of the gap, on the line leaving the source.
    fn kept(&self, link: &Link) -> Option<Kept> {
        let width = link.label?;
        let (from, to) = (self.places[link.from], self.places[link.to]);
        let ((column, to_column), (row, to_row)) =
            ((self.columns.line(from.x), self.columns.line(to.x)), (self.rows.line(from.y), self.rows.line(to.y)));
        let ((x, y), (block_width, block_height)) = (self.corners[link.from], self.sizes[link.from]);
        let sideways = |side: Direction| matches!(side, Direction::Left | Direction::Right);
        if row == to_row && column.abs_diff(to_column) == 1 && sideways(link.sides.from) && sideways(link.sides.to) {
            let (start, gap) = self.columns.gap_after(column.min(to_column));
            Some(Kept { edge: link.edge, x: start + (gap - width) / 2, y: y + (block_height - 1) / 2, width })
        } else if column == to_column && row.abs_diff(to_row) == 1 && !sideways(link.sides.from) && !sideways(link.sides.to) {
            let (start, gap) = self.rows.gap_after(row.min(to_row));
            Some(Kept { edge: link.edge, x: (x + (block_width - 1) / 2 - (width - 1) / 2).max(0), y: start + gap / 2, width })
        } else {
            None
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const BOX: (i32, i32) = (9, 3);

    fn link(from: usize, to: usize, sides: [Direction; 2]) -> Link {
        Link { from, to, middles: [(4, 1), (4, 1)], sides: Sides { from: sides[0], to: sides[1] }, edge: 0, label: None }
    }

    fn places_of(blocks: usize, links: &[Link]) -> Vec<(i32, i32)> {
        places(blocks, links, Sideways::Beside).into_iter().map(|place| (place.x, place.y)).collect()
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
        let links = [Link { middles: [(7, 1), (0, 0)], ..link(0, 1, [Direction::Down, Direction::Up]) }];

        let placed = placed(&[(15, 3), (1, 1)], &links, Gaps { columns: 4, rows: 3 }, Sideways::Beside);

        assert_eq!(placed.corners, [(0, 0), (7, 6)]);
    }

    #[test]
    fn a_block_beside_a_bigger_one_stands_in_line_with_the_node_its_link_joins_there() {
        let into_group = Link { middles: [(4, 1), (6, 3)], ..link(0, 1, [Direction::Right, Direction::Left]) };

        let placed = placed(&[BOX, (20, 15)], &[into_group], Gaps { columns: 4, rows: 3 }, Sideways::Beside);

        assert_eq!(placed.corners, [(0, 2), (13, 0)]);
    }

    #[test]
    fn a_label_between_two_blocks_side_by_side_widens_their_gap_and_keeps_its_room() {
        let labelled = Link { label: Some(10), ..link(0, 1, [Direction::Right, Direction::Left]) };

        let placed = placed(&[BOX, BOX], &[labelled], Gaps { columns: 4, rows: 3 }, Sideways::Beside);

        assert_eq!(placed.corners, [(0, 0), (23, 0)]);
        assert_eq!(placed.labels, [Kept { edge: 0, x: 11, y: 1, width: 10 }]);
    }

    #[test]
    fn a_label_between_two_blocks_one_above_the_other_keeps_the_middle_row_of_their_gap() {
        let labelled = Link { label: Some(5), ..link(0, 1, [Direction::Down, Direction::Up]) };

        let placed = placed(&[BOX, BOX], &[labelled], Gaps { columns: 4, rows: 3 }, Sideways::Beside);

        assert_eq!(placed.labels, [Kept { edge: 0, x: 2, y: 4, width: 5 }]);
    }
}
