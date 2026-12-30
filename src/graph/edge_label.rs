//! Where each edge's label goes: on the longest straight run of its path that has room, else beside it, at the
//! middle of the run before anywhere along it.

use std::collections::{HashMap, HashSet};

use vt_canvas::{Direction, Point, Rect};

use super::diagram::Diagram;
use super::holds;
use super::layout::Placement;
use super::repeat;
use super::route::{Grid, Route, Use, neighbour, step_direction};
use crate::label::Label;

/// Cells along an end's straight run its text may stand beside, from the cell next to the node.
const NEAR_AN_END: usize = 4;

/// Where an edge's texts at its ends go.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub(super) struct EndLabels {
    pub(super) start: Option<Rect>,
    pub(super) end: Option<Rect>,
}

/// A label's top-left cell for each edge, `None` for an edge without a label or without room for it.
///
/// The room the layout kept for a label is free for that label only, until it is placed.
/// A label left without room tries again once every other is placed, and may then stand past the lines hugging its
/// edge, or beside its arrow.
/// A loop's label has the place the layout gave it with the loop.
/// A count alone goes across a horizontal run or right beside a vertical one, else as a label.
pub(super) fn place(diagram: &Diagram, routes: &[Route], grid: &Grid, placement: &Placement) -> Vec<Option<Rect>> {
    let mut grid = grid.clone();
    let kept = &placement.labels;
    let place_one = |grid: &mut Grid, index: usize, kept: Option<Rect>, reach: Reach| {
        let width = diagram.edges[index].label.as_ref()?.width;
        if let Some(round) = &placement.loops[index] {
            return round.label;
        }
        if let Some(kept) = kept {
            grid.release(index, kept);
        }
        if let Some(rect) = kept.zip(placement.lines[index]).and_then(|(kept, line)| off_the_line(grid, &routes[index], kept, line)) {
            block(grid, rect);
            return Some(rect);
        }
        let count = repeat::shows_only_its_count(&diagram.edges[index]).then(|| count_spot(grid, &routes[index], width, kept)).flatten();
        let rect = count.or_else(|| spot(grid, &routes[index], width, kept, reach))?;
        block(grid, rect);
        Some(rect)
    };
    let near: Vec<Option<Rect>> = (0..routes.len()).map(|index| place_one(&mut grid, index, kept[index], Reach::Near)).collect();
    near.into_iter().enumerate().map(|(index, rect)| rect.or_else(|| place_one(&mut grid, index, None, Reach::Far))).collect()
}

/// The room `kept` for the label of an edge but for its `line` and the cell beside it, when the edge does run down or up
/// that line there and nothing else took the room.
fn off_the_line(grid: &Grid, route: &Route, kept: Rect, line: u16) -> Option<Rect> {
    let x = if line == kept.x { kept.x + 2 } else { kept.x };
    let rect = Rect { x, width: kept.width.saturating_sub(2), ..kept };
    let runs = route.straight().any(|(cell, sideways)| cell == Point::new(line, kept.y) && !sideways);
    let free = padded(rect).is_some_and(|padded| cells(padded).all(|cell| grid.get(cell) == Use::Free));
    (runs && free).then_some(rect)
}

/// The edges whose label names no edge for sure: it found no room, or it stands only on or beside cells its edge shares
/// with one between other blocks.
pub(super) fn lost(diagram: &Diagram, routes: &[Route], labels: &[Option<Rect>]) -> Vec<usize> {
    if labels.iter().zip(&diagram.edges).all(|(label, edge)| label.is_none() && edge.label.is_none()) {
        return Vec::new();
    }
    let ends = |edge: usize| (diagram.edges[edge].from, diagram.edges[edge].to);
    let mut passing: HashMap<Point, usize> = HashMap::new();
    let mut shared_cells: HashSet<Point> = HashSet::new();
    for (edge, cell) in routes.iter().enumerate().flat_map(|(edge, route)| route.cells.iter().map(move |cell| (edge, *cell))) {
        if ends(*passing.entry(cell).or_insert(edge)) != ends(edge) {
            shared_cells.insert(cell);
        }
    }
    let shared = |label: Rect, route: &Route| {
        let beside = Rect::new(label.x.saturating_sub(2), label.y, label.width + 2 + label.x.min(2), 1);
        let above_and_below = Rect::new(label.x, label.y.saturating_sub(1), label.width, 2 + label.y.min(1));
        let near = |cell: &&Point| holds(beside, **cell) || holds(above_and_below, **cell);
        let under: Vec<&Point> = route.cells.iter().filter(|cell| holds(label, **cell)).collect();
        let cells = if under.is_empty() { route.cells.iter().filter(near).collect() } else { under };
        !cells.is_empty() && cells.iter().all(|cell| shared_cells.contains(cell))
    };
    let labelled = (0..routes.len()).filter(|&edge| diagram.edges[edge].label.is_some());
    labelled.filter(|&edge| labels[edge].is_none_or(|label| shared(label, &routes[edge]))).collect()
}

/// Each edge's texts at its ends, beside the straight run leaving each end, as near the node as there is room and
/// clear of the labels `placed` already; `None` where there is none.
pub(super) fn place_ends(diagram: &Diagram, routes: &[Route], grid: &Grid, placed: &[Option<Rect>]) -> Vec<EndLabels> {
    let mut grid = grid.clone();
    for rect in placed.iter().flatten() {
        block(&mut grid, *rect);
    }
    diagram
        .edges
        .iter()
        .zip(routes)
        .map(|(edge, route)| {
            let leaving: Vec<Point> = route.cells.iter().skip(1).copied().collect();
            let arriving: Vec<Point> = route.cells.iter().rev().copied().collect();
            let mut spot_beside = |label: Option<&Label>, run: &[Point]| {
                let rect = beside_end(&grid, run, label?.width)?;
                block(&mut grid, rect);
                Some(rect)
            };
            EndLabels { start: spot_beside(edge.start_label.as_ref(), &leaving), end: spot_beside(edge.end_label.as_ref(), &arriving) }
        })
        .collect()
}

/// Beside the straight run starting at `run`'s first cell, the cell next to the node: right of a vertical run, else
/// left; above a horizontal run, else below, reaching towards the node.
fn beside_end(grid: &Grid, run: &[Point], width: u16) -> Option<Rect> {
    let towards_node = step_direction(*run.get(1)?, run[0]);
    let straight = run.windows(2).take_while(|pair| step_direction(pair[1], pair[0]) == towards_node).count() + 1;
    let spots = run.iter().take(straight.min(NEAR_AN_END)).flat_map(|&cell| match towards_node {
        Direction::Up | Direction::Down => [Some((cell.x + 2, cell.y)), cell.x.checked_sub(width + 1).map(|x| (x, cell.y))],
        Direction::Right => {
            let x = (cell.x + 1).checked_sub(width);
            [x.zip(cell.y.checked_sub(1)), x.map(|x| (x, cell.y + 1))]
        }
        Direction::Left => [cell.y.checked_sub(1).map(|y| (cell.x, y)), Some((cell.x, cell.y + 1))],
    });
    spots
        .flatten()
        .map(|(x, y)| Rect::new(x, y, width, 1))
        .find(|rect| padded(*rect).is_some_and(|padded| cells(padded).all(|cell| grid.get(cell) == Use::Free)))
}

fn block(grid: &mut Grid, rect: Rect) {
    for cell in cells(rect) {
        grid.set(cell, Use::Blocked);
    }
}

/// The run through the room `kept` for the label comes first, then the longest; beside a run, the label stands as far
/// as `reach` lets once nearer spots have no room.
fn spot(grid: &Grid, route: &Route, width: u16, kept: Option<Rect>, reach: Reach) -> Option<Rect> {
    let runs = runs(route, kept, reach);
    let middle = || runs.iter().map(|run| (run, 0));
    let slid = || runs.iter().flat_map(|run| run.slides().map(move |slide| (run, slide)));
    let on = |cover: Cover| move |(run, slide): (&Run, i32)| run.on(grid, width, slide, cover);
    let beside = |reach: Reach| move |(run, slide): (&Run, i32)| run.beside(grid, width, slide, reach);
    middle()
        .find_map(on(Cover::Inside))
        .or_else(|| middle().find_map(beside(Reach::Near)))
        .or_else(|| slid().find_map(on(Cover::Inside)))
        .or_else(|| slid().find_map(beside(Reach::Near)))
        .or_else(|| middle().chain(slid()).find_map(on(Cover::Anywhere)))
        .or_else(|| match reach {
            Reach::Near => None,
            Reach::Far => middle().chain(slid()).find_map(beside(Reach::Far)),
        })
}

/// Where a count reads best: a vertical line stays whole beside it, as beside the count of a loop.
fn count_spot(grid: &Grid, route: &Route, width: u16, kept: Option<Rect>) -> Option<Rect> {
    let on_or_beside = |run: Run, slide: i32| {
        if run.horizontal { run.on(grid, width, slide, Cover::Inside) } else { run.beside(grid, width, slide, Reach::Near) }
    };
    runs(route, kept, Reach::Near)
        .into_iter()
        .find_map(|run| std::iter::once(0).chain(run.slides()).find_map(|slide| on_or_beside(run, slide)))
}

/// The straight pieces of `route`, the one through the room `kept` first, then the longest; far, the one into its
/// target too.
fn runs(route: &Route, kept: Option<Rect>, reach: Reach) -> Vec<Run> {
    let mut ends = route.corners();
    ends.extend((reach == Reach::Far).then_some(route.end));
    let mut runs: Vec<Run> = ends.windows(2).map(|ends| Run::new(ends[0], ends[1])).collect();
    runs.sort_by_key(|run| std::cmp::Reverse((kept.is_some_and(|kept| run.passes(kept)), run.inner)));
    runs
}

/// How far from its run a label beside it may stand.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Reach {
    /// With one free cell between them.
    Near,
    /// Past the lines running alongside it there, when another edge's line hugs it, and beside the cell its arrow is
    /// on too.
    Far,
}

/// Where a label across a vertical run may have the line under it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Cover {
    /// Off its first and last cell, so the line reads as going through it.
    Inside,
    /// Under any of its cells.
    Anywhere,
}

impl Cover {
    /// Cells at each end of a label `width` wide the line keeps off: a label of 1 or 2 cells has no cell between.
    fn inset(self, width: u16) -> u16 {
        u16::from(self == Self::Inside && width >= 3)
    }
}

/// A straight piece of a path, its ends left out.
#[derive(Debug, Clone, Copy)]
struct Run {
    from: Point,
    horizontal: bool,
    /// Cells between its ends.
    inner: u16,
}

impl Run {
    fn new(start: Point, end: Point) -> Self {
        let horizontal = start.y == end.y;
        let from = Point::new(start.x.min(end.x), start.y.min(end.y));
        let length = if horizontal { start.x.abs_diff(end.x) } else { start.y.abs_diff(end.y) };
        Self { from, horizontal, inner: length.saturating_sub(1) }
    }

    /// Whether the run goes through `rect`, its ends left out.
    fn passes(self, rect: Rect) -> bool {
        let (x, y) = (self.from.x, self.from.y);
        if self.horizontal {
            y == rect.y && x < rect.x + rect.width && rect.x < x + self.inner + 1
        } else {
            (rect.x..rect.x + rect.width).contains(&x) && (y + 1..=y + self.inner).contains(&rect.y)
        }
    }

    /// Cells a label may move along the run from its middle, the nearest first, each way in turn.
    fn slides(self) -> impl Iterator<Item = i32> {
        (1..=i32::from(self.inner)).flat_map(|cells| [cells, -cells])
    }

    /// Across a horizontal run, with a line cell left on each side; across a vertical run, in its lower half,
    /// centred on the line when there is room, else moved sideways as long as the line stays where `cover` lets it;
    /// `slide` cells along the run from there.
    fn on(self, grid: &Grid, width: u16, slide: i32, cover: Cover) -> Option<Rect> {
        if self.horizontal {
            let room = self.inner.checked_sub(width + 2)?;
            let rect = Rect::new(self.from.x + 2 + slid(room / 2, slide, 0..=room)?, self.from.y, width, 1);
            return padded(rect).filter(|clear| cells(*clear).all(|cell| grid.get(cell) == Use::Line { horizontal: true })).map(|_| rect);
        }
        let last = self.inner.checked_sub(1)?;
        let line = Point::new(self.from.x, self.from.y + 1 + slid(self.inner / 2, slide, 0..=last)?);
        if grid.get(line) != (Use::Line { horizontal: false }) {
            return None;
        }
        let centred = line.x.saturating_sub(width / 2);
        let inset = cover.inset(width);
        let (first, last) = ((line.x + 1 + inset).saturating_sub(width), line.x.saturating_sub(inset));
        let mut starts: Vec<u16> = (first..=last).collect();
        starts.sort_by_key(|start| start.abs_diff(centred));
        starts
            .into_iter()
            .map(|start| Rect::new(start, line.y, width, 1))
            .find(|rect| padded(*rect).is_some_and(|padded| cells(padded).all(|cell| cell == line || grid.get(cell) == Use::Free)))
    }

    /// Next to the run, `slide` cells along it from its middle, as far as `reach` lets, a free cell between the label
    /// and the last line it stands past: right of a vertical run, else left; above a horizontal run, else below.
    fn beside(self, grid: &Grid, width: u16, slide: i32, reach: Reach) -> Option<Rect> {
        let along = slid(1 + self.inner / 2, slide, 1..=self.inner.max(1))?;
        let past = |cell: Point, direction: Direction| match reach {
            Reach::Near => 0,
            Reach::Far => lines_alongside(grid, cell, direction),
        };
        let free = |rect: Rect| padded(rect).is_some_and(|padded| cells(padded).all(|cell| grid.get(cell) == Use::Free));
        if self.horizontal {
            let cell = Point::new(self.from.x + along, self.from.y);
            let x = cell.x.checked_sub(width / 2)?;
            let row = |direction: Direction| {
                let row_at = |rows: u16| if direction == Direction::Up { cell.y.checked_sub(rows) } else { Some(cell.y + rows) };
                let lines = past(cell, direction);
                let label = Rect::new(x, row_at(if lines == 0 { 1 } else { lines + 2 })?, width, 1);
                let clear = lines == 0 || free(Rect { y: row_at(lines + 1)?, ..label });
                (clear && free(label)).then_some(label)
            };
            return row(Direction::Up).or_else(|| row(Direction::Down));
        }
        let cell = Point::new(self.from.x, self.from.y + along);
        let spots = [
            Some((cell.x + 2 + past(cell, Direction::Right), cell.y)),
            cell.x.checked_sub(width + 1 + past(cell, Direction::Left)).map(|x| (x, cell.y)),
        ];
        spots.into_iter().flatten().map(|(x, y)| Rect::new(x, y, width, 1)).find(|rect| free(*rect))
    }
}

/// Cells from `cell` towards `direction` the lines running alongside it take, a free cell between two of them included.
fn lines_alongside(grid: &Grid, cell: Point, direction: Direction) -> u16 {
    let line = Use::Line { horizontal: matches!(direction, Direction::Up | Direction::Down) };
    let uses = std::iter::successors(neighbour(cell, direction), |&cell| neighbour(cell, direction)).map(|cell| grid.get(cell));
    let mut past = 0;
    for (index, used) in (1..).zip(uses) {
        if used == line {
            past = index;
        } else if used != Use::Free || index > past + 1 {
            break;
        }
    }
    past
}

/// `middle` moved by `slide` cells, when that stays `within` the run.
fn slid(middle: u16, slide: i32, within: std::ops::RangeInclusive<u16>) -> Option<u16> {
    u16::try_from(i32::from(middle) + slide).ok().filter(|moved| within.contains(moved))
}

/// `rect` and one cell more on its left and right, so a label never touches another drawing.
fn padded(rect: Rect) -> Option<Rect> {
    Some(Rect::new(rect.x.checked_sub(1)?, rect.y, rect.width + 2, 1))
}

fn cells(rect: Rect) -> impl Iterator<Item = Point> {
    (rect.x..rect.x + rect.width).map(move |x| Point::new(x, rect.y))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A grid with one straight line from `from` to `to`, both ends blocked as a route leaves them.
    fn grid_with_run(from: Point, to: Point) -> (Grid, Route) {
        let mut grid = Grid { width: 30, height: 12, cells: vec![Use::Free; 30 * 12] };
        let horizontal = from.y == to.y;
        let cells: Vec<Point> = if horizontal {
            (from.x..=to.x).map(|x| Point::new(x, from.y)).collect()
        } else {
            (from.y..=to.y).map(|y| Point::new(from.x, y)).collect()
        };
        for cell in &cells {
            grid.set(*cell, Use::Line { horizontal });
        }
        grid.set(from, Use::Blocked);
        grid.set(to, Use::Blocked);
        (grid, Route { cells, end: to })
    }

    /// The labels lost of `source`, a flowchart, once each edge goes through the cells of its route and no other.
    fn lost_of(source: &str, routes: &[&[(u16, u16)]], labels: &[Option<Rect>]) -> Vec<usize> {
        let diagram = crate::flowchart::read_source(source).unwrap();
        let route = |cells: &&[(u16, u16)]| Route { cells: cells.iter().map(|&(x, y)| Point::new(x, y)).collect(), end: Point::new(0, 9) };
        lost(&diagram, &routes.iter().map(route).collect::<Vec<_>>(), labels)
    }

    #[test]
    fn a_label_is_lost_without_room_or_beside_a_line_two_edges_share() {
        let source = "flowchart TB\n  A -->|one| C\n  B -->|two| C";
        let routes: [&[(u16, u16)]; 2] = [&[(5, 1), (5, 2), (5, 3), (5, 4)], &[(8, 1), (8, 2), (5, 2), (5, 3), (5, 4)]];
        let (own, shared) = (Some(Rect::new(4, 1, 3, 1)), Some(Rect::new(7, 4, 3, 1)));

        assert_eq!(lost_of(source, &routes, &[own, shared]), [1]);
        assert_eq!(lost_of(source, &routes, &[None, own]), [0]);
    }

    #[test]
    fn a_label_on_the_line_of_two_edges_between_the_same_blocks_is_not_lost() {
        let cells: &[(u16, u16)] = &[(5, 1), (5, 2), (5, 3)];
        let label = Some(Rect::new(4, 2, 3, 1));

        assert_eq!(lost_of("flowchart TB\n  A -->|one| B\n  A --> B", &[cells, cells], &[label, None]), [0; 0]);
    }

    #[test]
    fn a_label_goes_across_a_long_enough_horizontal_run() {
        let (grid, route) = grid_with_run(Point::new(0, 5), Point::new(12, 5));

        assert_eq!(spot(&grid, &route, 3, None, Reach::Near), Some(Rect::new(5, 5, 3, 1)));
    }

    #[test]
    fn a_label_goes_across_a_vertical_run_in_its_lower_half() {
        let (grid, route) = grid_with_run(Point::new(10, 0), Point::new(10, 4));

        assert_eq!(spot(&grid, &route, 3, None, Reach::Near), Some(Rect::new(9, 2, 3, 1)));
    }

    #[test]
    fn a_label_slides_sideways_to_keep_clear_of_a_neighbour() {
        let (mut grid, route) = grid_with_run(Point::new(10, 0), Point::new(10, 4));
        grid.set(Point::new(7, 2), Use::Blocked);

        assert_eq!(spot(&grid, &route, 3, None, Reach::Near), Some(Rect::new(9, 2, 3, 1)));
        assert_eq!(spot(&grid, &route, 5, None, Reach::Near), Some(Rect::new(9, 2, 5, 1)));
    }

    #[test]
    fn a_label_too_wide_for_a_horizontal_run_goes_above_it() {
        let (grid, route) = grid_with_run(Point::new(4, 5), Point::new(10, 5));

        assert_eq!(spot(&grid, &route, 6, None, Reach::Near), Some(Rect::new(4, 4, 6, 1)));
    }

    #[test]
    fn a_label_across_a_vertical_run_goes_beside_it_before_standing_with_the_line_under_its_end() {
        let (mut grid, route) = grid_with_run(Point::new(10, 0), Point::new(10, 4));
        grid.set(Point::new(8, 2), Use::Blocked);

        assert_eq!(spot(&grid, &route, 3, None, Reach::Near), Some(Rect::new(12, 2, 3, 1)));
    }

    #[test]
    fn a_label_with_no_other_room_stands_across_its_line_with_the_line_under_its_end() {
        let (mut grid, route) = grid_with_run(Point::new(10, 0), Point::new(10, 4));
        for y in 1..=3 {
            grid.set(Point::new(8, y), Use::Blocked);
            grid.set(Point::new(14, y), Use::Blocked);
        }

        assert_eq!(spot(&grid, &route, 3, None, Reach::Near), Some(Rect::new(10, 2, 3, 1)));
    }

    #[test]
    fn a_label_in_the_middle_of_a_horizontal_run_keeps_a_line_cell_off_a_crossing() {
        let (mut grid, route) = grid_with_run(Point::new(0, 5), Point::new(12, 5));
        grid.set(Point::new(8, 5), Use::Blocked);
        for y in [4, 6] {
            for x in 0..30 {
                grid.set(Point::new(x, y), Use::Blocked);
            }
        }

        assert_eq!(spot(&grid, &route, 3, None, Reach::Near), Some(Rect::new(4, 5, 3, 1)));
    }

    #[test]
    fn a_label_slides_along_a_horizontal_run_past_a_crossing_in_its_middle() {
        let (mut grid, route) = grid_with_run(Point::new(0, 5), Point::new(12, 5));
        grid.set(Point::new(6, 5), Use::Blocked);
        for y in [4, 6] {
            for x in 0..30 {
                grid.set(Point::new(x, y), Use::Blocked);
            }
        }

        assert_eq!(spot(&grid, &route, 3, None, Reach::Near), Some(Rect::new(8, 5, 3, 1)));
    }

    #[test]
    fn a_label_slides_along_a_vertical_run_to_the_nearest_row_with_room() {
        let (mut grid, route) = grid_with_run(Point::new(10, 0), Point::new(10, 8));
        for y in [3, 4, 5] {
            for x in [8, 12] {
                grid.set(Point::new(x, y), Use::Blocked);
            }
        }

        assert_eq!(spot(&grid, &route, 3, None, Reach::Near), Some(Rect::new(9, 6, 3, 1)));
    }

    #[test]
    fn a_label_goes_on_the_run_through_the_room_kept_for_it_before_a_longer_one() {
        let (mut grid, down) = grid_with_run(Point::new(10, 5), Point::new(10, 8));
        let (_, across) = grid_with_run(Point::new(10, 8), Point::new(25, 8));
        for cell in &across.cells[1..] {
            grid.set(*cell, Use::Line { horizontal: true });
        }
        let route = Route { cells: down.cells.iter().chain(&across.cells[1..]).copied().collect(), end: across.end };

        assert_eq!(spot(&grid, &route, 3, None, Reach::Near), Some(Rect::new(16, 8, 3, 1)));
        assert_eq!(spot(&grid, &route, 3, Some(Rect::new(9, 7, 3, 1)), Reach::Near), Some(Rect::new(9, 7, 3, 1)));
    }

    #[test]
    fn room_kept_for_another_label_is_not_free_until_released() {
        let (mut grid, route) = grid_with_run(Point::new(10, 0), Point::new(10, 4));
        grid.set(Point::new(9, 2), Use::Kept { edge: 7, horizontal: false });

        let mut released = grid.clone();
        released.release(7, Rect::new(9, 2, 1, 1));

        assert_eq!(spot(&grid, &route, 3, None, Reach::Near), Some(Rect::new(12, 2, 3, 1)));
        assert_eq!(spot(&released, &route, 3, None, Reach::Near), Some(Rect::new(9, 2, 3, 1)));
    }

    #[test]
    fn a_label_goes_beside_a_run_with_no_cell_between_its_ends() {
        let (grid, route) = grid_with_run(Point::new(4, 5), Point::new(5, 5));

        assert_eq!(spot(&grid, &route, 2, None, Reach::Near), Some(Rect::new(4, 4, 2, 1)));
    }

    #[test]
    fn a_label_hugged_by_another_edge_s_line_goes_past_that_line() {
        let (mut grid, run) = grid_with_run(Point::new(10, 0), Point::new(10, 4));
        let route = Route { cells: run.cells[..4].to_vec(), end: run.end };
        for y in 0..=4 {
            grid.set(Point::new(11, y), Use::Line { horizontal: false });
            grid.set(Point::new(9, y), Use::Blocked);
        }

        assert_eq!(spot(&grid, &route, 3, None, Reach::Near), None);
        assert_eq!(spot(&grid, &route, 3, None, Reach::Far), Some(Rect::new(13, 2, 3, 1)));
    }

    #[test]
    fn a_label_past_a_line_hugging_a_horizontal_run_keeps_a_row_clear_of_that_line() {
        let (mut grid, route) = grid_with_run(Point::new(4, 5), Point::new(10, 5));
        for x in 0..30 {
            grid.set(Point::new(x, 4), Use::Line { horizontal: true });
            grid.set(Point::new(x, 6), Use::Blocked);
        }

        assert_eq!(spot(&grid, &route, 6, None, Reach::Near), None);
        assert_eq!(spot(&grid, &route, 6, None, Reach::Far), Some(Rect::new(4, 2, 6, 1)));
    }

    #[test]
    fn a_label_past_a_line_hugging_a_horizontal_run_stays_off_a_row_between_that_is_not_free() {
        let (mut grid, route) = grid_with_run(Point::new(4, 5), Point::new(10, 5));
        for x in 0..30 {
            grid.set(Point::new(x, 3), Use::Border);
            grid.set(Point::new(x, 4), Use::Line { horizontal: true });
            grid.set(Point::new(x, 6), Use::Blocked);
        }

        assert_eq!(spot(&grid, &route, 6, None, Reach::Far), None);
    }

    #[test]
    fn a_label_with_no_room_along_a_loop_goes_beside_its_arrow() {
        let mut grid = Grid { width: 30, height: 12, cells: vec![Use::Blocked; 30 * 12] };
        let route = Route { cells: vec![Point::new(5, 5), Point::new(5, 6), Point::new(6, 6)], end: Point::new(6, 5) };
        for x in 7..20 {
            grid.set(Point::new(x, 6), Use::Free);
        }

        assert_eq!(spot(&grid, &route, 6, None, Reach::Near), None);
        assert_eq!(spot(&grid, &route, 6, None, Reach::Far), Some(Rect::new(8, 6, 6, 1)));
    }

    #[test]
    fn a_label_with_no_free_cells_around_its_run_finds_no_room() {
        let (mut grid, route) = grid_with_run(Point::new(0, 5), Point::new(6, 5));
        for y in [4, 6] {
            for x in 0..30 {
                grid.set(Point::new(x, y), Use::Blocked);
            }
        }

        assert_eq!(spot(&grid, &route, 6, None, Reach::Near), None);
    }
}
