//! One edge's cheapest path on the grid, paying for each bend and crossing.

use std::collections::{BTreeSet, HashMap};
use std::ops::Range;

use vt_canvas::{Direction, Point, Rect};

use super::grid::{Grid, Use};
use super::trunk::Tap;
use super::{Route, Straight, neighbour, step_direction};
use crate::cell::cell;
use crate::error::Error;
use crate::graph::budget::Budget;
use crate::graph::holds;
use crate::graph::port::Join;

/// A step; every other price is counted in steps, and what is left under one step only tells equal paths apart.
const STEP: u32 = 256;
const BEND: u32 = 4 * STEP;
const CROSSING: u32 = 6 * STEP;
/// Turning on the last cell of an edge without a head there, on top of the bend: a path with room turns before it.
const TURN_AT_THE_END: u32 = 3 * STEP;
/// Leaving or entering a block through another side than the one facing the other end.
const OTHER_SIDE: u32 = 12 * STEP;
/// Running through the room kept for another edge's label, or across the room kept for its own.
const KEPT: u32 = 3 * STEP;
/// Running through the room kept for a label, for an edge without one: the layout gave it a place beside that room,
/// so it pays more than going round with two bends.
const KEPT_UNLABELLED: u32 = 14 * STEP;
/// Leaving or joining a trunk where it runs straight, which adds a junction; where it turns there is one already.
const JUNCTION: u32 = 3 * STEP;
/// The most a turn pays for standing away from where turns best stand.
const STRAY: u32 = 15;
/// Running right beside the border of a node, a cell, or of the side of one of its own ends: the line reads as the node's own.
const HUG: u32 = 5 * STEP / 2;
/// Passing behind a frame's title, on top of crossing the frame.
const BEHIND_A_TITLE: u32 = 4 * STEP;
/// Leaving a label without the room held for it: for its edge, reaching the target or a trunk into it without having
/// run through that room, and for another one, a cell of it.
const OUT_OF_ROOM: u32 = 30 * STEP;
const HEADINGS: [Direction; 4] = [Direction::Up, Direction::Right, Direction::Down, Direction::Left];

/// A route and the cells of it no earlier route laid: the others are its trunk's.
pub(super) struct Found {
    pub(super) route: Route,
    pub(super) own: Range<usize>,
    /// Where it leaves an earlier route and where it joins one.
    pub(super) left: Option<Tap>,
    pub(super) joined: Option<Tap>,
}

/// Where a search ends: on a border cell of the target, or on a route of its trunk.
#[derive(Debug, Clone, Copy)]
enum Finish {
    Border(Point),
    Trunk(Tap),
}

/// One edge's search: from a border cell of `from`, out and round, into a border cell of `to`.
pub(super) struct Search<'a> {
    pub(super) grid: &'a Grid,
    pub(super) edge: u16,
    pub(super) from: Rect,
    pub(super) to: Rect,
    /// The preferred way out of `from` and into `to`.
    pub(super) exit: Join,
    pub(super) entry: Join,
    /// Where it may leave the routes sharing its way out, and join those sharing its way in.
    pub(super) leaving: &'a [Tap],
    pub(super) joining: &'a [Tap],
    pub(super) routes: &'a [Option<Route>],
    pub(super) straight: Straight,
    pub(super) labelled: bool,
    /// The room held for its label: it goes through there before it joins a trunk.
    pub(super) room: Option<Rect>,
    /// The edges whose label has its room held.
    pub(super) held: &'a BTreeSet<usize>,
    /// Whether the edge names its sides: it then leaves and joins through the sides of its joins only.
    pub(super) named: bool,
}

impl Search<'_> {
    /// The cheapest route, none when no path joins the ends; refused once the searches spend the budget.
    pub(super) fn run(&self, budget: &mut Budget) -> Result<Option<Found>, Error> {
        budget.start(self.states() * if self.room.is_some() { 2 } else { 1 });
        let mut best: Option<(u32, usize, Finish)> = None;
        let joining: HashMap<Point, Tap> = self.joining.iter().map(|tap| (tap.cell, *tap)).collect();
        let joining_at = |cell: Point| if self.grid.get(cell) == Use::Free { None } else { joining.get(&cell) };
        // A tap with a toll costs at least the way to the toll-free tap its toll leads to, so the estimate needs only those.
        let toll_free = self.joining.iter().filter(|tap| tap.toll == 0);
        let target = toll_free.fold(self.to, |target, tap| around(target, tap.cell));
        let towards = Towards { target, room: self.room };
        let ports =
            self.ports_of(self.from).filter_map(|(cell, outward)| Some((cell, outward, self.away(self.from, self.exit, cell, outward)?)));
        for (cell, heading, price) in ports.chain(self.leaving.iter().flat_map(|tap| self.ways_off(*tap))) {
            let state = self.state(cell, heading, self.room.is_none());
            if price < budget.cost(state) {
                budget.reach(state, price, None, towards.estimate(cell, self.room.is_none()));
            }
        }
        while let Some((estimate_through, state)) = budget.next()? {
            if best.is_some_and(|(total, ..)| estimate_through >= total) {
                break;
            }
            let (cell, heading, through) = self.cell_of(state);
            let past_the_room = if through { 0 } else { OUT_OF_ROOM };
            for direction in HEADINGS {
                let Some(next) = neighbour(cell, direction).filter(|_| direction != heading.opposite()) else { continue };
                let finish = match joining_at(next) {
                    Some(&tap) => self.joining_cost(cell, heading, direction, tap).map(|price| (past_the_room + price, Finish::Trunk(tap))),
                    None => self.arrival(cell, heading, next, direction).map(|price| (past_the_room + STEP + price, Finish::Border(next))),
                };
                if let Some((price, finish)) = finish {
                    let total = budget.cost(state) + price;
                    if best.is_none_or(|(known, ..)| total < known) {
                        best = Some((total, state, finish));
                    }
                    continue;
                }
                let Some(step) = self.step_cost(cell, heading, next, direction) else { continue };
                let through = through || self.in_its_room(next, direction);
                let next_state = self.state(next, direction, through);
                let next_cost = budget.cost(state) + step;
                if next_cost < budget.cost(next_state) {
                    budget.reach(next_state, next_cost, Some(state), towards.estimate(next, through));
                }
            }
        }
        Ok(best.map(|(_, state, finish)| self.found(self.path(budget, state), finish)))
    }

    /// The whole route: the trunk up to where the searched `path` leaves it, the path, then the trunk it joins.
    fn found(&self, path: Vec<Point>, finish: Finish) -> Found {
        let shared = |tap: &Tap| self.routes[tap.route].as_ref().map(|route| (route, tap.position));
        let left = path.first().and_then(|first| self.leaving.iter().find(|tap| tap.cell == *first)).copied();
        let mut cells: Vec<Point> =
            left.as_ref().and_then(shared).map_or_else(Vec::new, |(route, position)| route.cells[..position].to_vec());
        let own = cells.len()..cells.len() + path.len();
        cells.extend(path);
        let (end, joined) = match finish {
            Finish::Border(end) => (end, None),
            Finish::Trunk(tap) => match shared(&tap) {
                Some((route, position)) => {
                    cells.extend(&route.cells[position..]);
                    (route.end, Some(tap))
                }
                None => (tap.cell, None),
            },
        };
        Found { route: Route { cells, end }, own, left, joined }
    }

    /// The ways a route may leave its trunk at `tap`, each with its price: any way but along the trunk, for
    /// nothing where the trunk turns already, else for the junction it adds.
    fn ways_off(&self, tap: Tap) -> impl Iterator<Item = (Point, Direction, u32)> + '_ {
        let along = self.routes[tap.route].as_ref().and_then(|route| directions_at(route, tap.position));
        let past_the_tips = !within(tap.cell, self.from, self.straight.from);
        HEADINGS.into_iter().filter_map(move |heading| {
            let (arriving, leaving) = along.filter(|_| past_the_tips)?;
            let free = heading != leaving && heading != arriving.opposite();
            free.then_some((tap.cell, heading, if arriving == leaving { JUNCTION } else { 0 }))
        })
    }

    /// What joining the trunk at `tap` costs, coming from `cell`, a free cell, its toll included; never among the cells
    /// kept straight for its tips.
    fn joining_cost(&self, cell: Point, heading: Direction, direction: Direction, tap: Tap) -> Option<u32> {
        if within(tap.cell, self.to, self.straight.to) {
            return None;
        }
        let turning = match (direction != heading, self.grid.get(cell)) {
            (false, Use::Free | Use::Kept { .. }) => 0,
            (true, Use::Free) => BEND + self.stray(cell),
            (true, Use::Kept { .. }) => BEND + KEPT + self.stray(cell),
            _ => return None,
        };
        let (arriving, leaving) = self.routes[tap.route].as_ref().and_then(|route| directions_at(route, tap.position))?;
        Some(STEP + turning + STEP.saturating_mul(tap.toll) + if arriving == leaving { JUNCTION } else { 0 })
    }

    /// What arriving costs when `next` is a free border cell of the target, entered from a free cell.
    ///
    /// A head goes on that cell, which its line then runs straight through; one without a head may turn there up or
    /// down, never sideways.
    fn arrival(&self, cell: Point, heading: Direction, next: Point, direction: Direction) -> Option<u32> {
        let inward = sides(self.to, next).any(|side| side == direction.opposite()) && self.joinable(next);
        let turn = match (direction == heading, direction) {
            (true, _) => Some(0),
            (false, _) if self.straight.to > 0 => None,
            (false, Direction::Down | Direction::Up) => Some(BEND + TURN_AT_THE_END),
            (false, _) => None,
        };
        let cost = turn.filter(|_| inward && matches!(self.grid.get(cell), Use::Free | Use::Kept { .. }))?;
        Some(cost + self.away(self.to, self.entry, next, direction)?)
    }

    /// What moving from `cell` to `next` costs, `None` where it may not go.
    fn step_cost(&self, cell: Point, heading: Direction, next: Point, direction: Direction) -> Option<u32> {
        if (direction != heading && self.at_tips(cell))
            || (self.at_tips(next) && !matches!(self.grid.get(next), Use::Free | Use::Kept { .. }))
        {
            return None;
        }
        let turning = match (direction != heading, self.grid.get(cell)) {
            (false, _) => 0,
            (true, Use::Free) => BEND + self.stray(cell),
            (true, Use::Kept { .. }) => BEND + KEPT + self.stray(cell),
            (true, _) => return None,
        };
        let horizontal = matches!(direction, Direction::Left | Direction::Right);
        let entering = match self.grid.get(next) {
            Use::Free => STEP,
            Use::Kept { edge, horizontal: line } if edge == self.edge && line == horizontal => STEP,
            Use::Kept { edge, .. } if edge != self.edge && self.held.contains(&usize::from(edge)) => STEP + OUT_OF_ROOM,
            Use::Kept { .. } if !self.labelled => STEP + KEPT_UNLABELLED,
            Use::Kept { .. } => STEP + KEPT,
            Use::Line { horizontal: line } | Use::Trunk { horizontal: line } if line != horizontal => STEP + CROSSING,
            Use::Title if !horizontal => STEP + CROSSING + BEHIND_A_TITLE,
            _ => return None,
        };
        Some(entering + turning + self.hugging(next, horizontal))
    }

    /// What running through `cell` right beside a node costs: a line there hides the node's side from the edges
    /// joining it. Beside the edge's own ends only running up or down their left or right side pays, so an edge keeps
    /// a free column before it turns along its end; edges part and meet right under or over their ends.
    fn hugging(&self, cell: Point, horizontal: bool) -> u32 {
        let beside = if horizontal { [Direction::Up, Direction::Down] } else { [Direction::Left, Direction::Right] };
        let own = |cell: Point| holds(self.from, cell) || holds(self.to, cell);
        let hugs = beside
            .into_iter()
            .filter_map(|side| neighbour(cell, side))
            .any(|beside| self.grid.get(beside) == Use::Border && !(horizontal && own(beside)));
        if hugs { HUG } else { 0 }
    }

    /// How far a turn at `cell` stands from where this edge's turns read best, right after its source: two cells off
    /// it sideways, one below or above it, so edges leaving one block turn together and a label has the rest of the
    /// way. An edge sharing its way in and not its way out turns best two cells below or above, after a stub, so edges
    /// from blocks side by side meet on one line clear of their borders.
    fn stray(&self, cell: Point) -> u32 {
        let gap = |value: u16, start: u16, length: u16| {
            u32::from(start.saturating_sub(value)) + u32::from(value.saturating_sub(start + length - 1))
        };
        let off = |gap: u32, best: u32| if gap == 0 { 0 } else { gap.abs_diff(best) };
        let ahead = if self.entry.trunk.is_some() && self.exit.trunk.is_none() { 2 } else { 1 };
        let from = self.from;
        (off(gap(cell.x, from.x, from.width), 2) + off(gap(cell.y, from.y, from.height), ahead)).min(STRAY)
    }

    /// Whether `cell` is among those kept straight next to either end: a turn or a crossing there would break its
    /// tips.
    fn at_tips(&self, cell: Point) -> bool {
        within(cell, self.from, self.straight.from) || within(cell, self.to, self.straight.to)
    }

    /// The border cells of `rect` an edge may still join, each with the direction leading out.
    fn ports_of(&self, rect: Rect) -> impl Iterator<Item = (Point, Direction)> + '_ {
        let (right, bottom) = (rect.x + rect.width - 1, rect.y + rect.height - 1);
        let rows = (rect.x..=right).flat_map(move |x| [Point::new(x, rect.y), Point::new(x, bottom)]);
        let columns = (rect.y..=bottom).flat_map(move |y| [Point::new(rect.x, y), Point::new(right, y)]);
        rows.chain(columns).filter(|cell| self.joinable(*cell)).flat_map(move |cell| sides(rect, cell).map(move |outward| (cell, outward)))
    }

    /// A node's border or a frame's side no earlier edge joins; under a frame's title too, which the arrow stays clear of.
    fn joinable(&self, cell: Point) -> bool {
        matches!(self.grid.get(cell), Use::Border | Use::Hub | Use::Line { .. } | Use::Trunk { .. } | Use::Title)
    }

    /// What going through `cell` of `rect`'s border `heading` costs, `None` through another side than the one an
    /// edge naming its sides joins `rect` through.
    fn away(&self, rect: Rect, best: Join, cell: Point, heading: Direction) -> Option<u32> {
        (!self.named || heading == best.heading).then(|| away(rect, best, cell, heading))
    }

    fn path(&self, budget: &Budget, last: usize) -> Vec<Point> {
        let mut cells: Vec<Point> =
            std::iter::successors(Some(last), |&state| budget.previous(state)).map(|state| self.cell_of(state).0).collect();
        cells.reverse();
        cells
    }

    /// Whether an edge entering `cell` going `heading` runs through the room kept for its label.
    fn in_its_room(&self, cell: Point, heading: Direction) -> bool {
        let horizontal = matches!(heading, Direction::Left | Direction::Right);
        self.grid.get(cell) == Use::Kept { edge: self.edge, horizontal }
    }

    /// States of an edge that is through the room kept for its label, or has none; as many before it.
    fn states(&self) -> usize {
        self.grid.width * self.grid.height * 4
    }

    fn state(&self, cell: Point, heading: Direction, through: bool) -> usize {
        let heading = HEADINGS.iter().position(|&known| known == heading).unwrap_or(0);
        let state = (usize::from(cell.y) * self.grid.width + usize::from(cell.x)) * 4 + heading;
        if through { state } else { self.states() + state }
    }

    fn cell_of(&self, state: usize) -> (Point, Direction, bool) {
        let through = state < self.states();
        let state = if through { state } else { state - self.states() };
        let index = state / 4;
        let heading = HEADINGS[state % 4];
        (Point::new(cell(index % self.grid.width), cell(index / self.grid.width)), heading, through)
    }
}

/// What going through `cell` of `rect`'s border `heading` costs: twice the cells from the join it is best drawn with
/// on the same side, else the price of another side and of how far from that side's middle it is.
fn away(rect: Rect, best: Join, cell: Point, heading: Direction) -> u32 {
    if heading == best.heading {
        2 * STEP * u32::from(cell.x.abs_diff(best.cell.x) + cell.y.abs_diff(best.cell.y))
    } else {
        OTHER_SIDE + STEP * off_centre(rect, cell)
    }
}

/// Half the distance from `cell` to the middle of its side of `rect`, so edges join nodes near the middle.
fn off_centre(rect: Rect, cell: Point) -> u32 {
    let distance = |value: u16, start: u16, length: u16| (u32::from(value) * 2).abs_diff(u32::from(start) * 2 + u32::from(length) - 1);
    let offset = if cell.y == rect.y || cell.y == rect.y + rect.height - 1 {
        distance(cell.x, rect.x, rect.width)
    } else {
        distance(cell.y, rect.y, rect.height)
    };
    (offset + 2) / 4
}

/// The directions out of `rect` through `cell`, a border cell that is not a corner: one for a block of three rows
/// and columns or more, both ways across a bar one cell thick, every way out of a single cell.
fn sides(rect: Rect, cell: Point) -> impl Iterator<Item = Direction> {
    let (right, bottom) = (rect.x + rect.width - 1, rect.y + rect.height - 1);
    let across = (rect.x + 1..right).contains(&cell.x) || (rect.width == 1 && cell.x == rect.x);
    let down = (rect.y + 1..bottom).contains(&cell.y) || (rect.height == 1 && cell.y == rect.y);
    let up = across && cell.y == rect.y;
    let thick = rect.height > 1 && rect.width > 1;
    [
        (up, Direction::Up),
        (across && cell.y == bottom && !(up && thick), Direction::Down),
        (down && cell.x == rect.x, Direction::Left),
        (down && cell.x == right && !(cell.x == rect.x && thick), Direction::Right),
    ]
    .into_iter()
    .filter_map(|(out, direction)| out.then_some(direction))
}

/// Whether `cell` lies outside `rect`, `cells` or fewer away from it, diagonally included.
fn within(cell: Point, rect: Rect, cells: u16) -> bool {
    let gap = |value: u16, start: u16, length: u16| start.saturating_sub(value).max(value.saturating_sub(start + length - 1));
    let away = gap(cell.x, rect.x, rect.width).max(gap(cell.y, rect.y, rect.height));
    cells > 0 && (1..=cells).contains(&away)
}

/// Where a search heads: its target, through the room kept for its label when it has one.
#[derive(Debug, Clone, Copy)]
struct Towards {
    target: Rect,
    room: Option<Rect>,
}

impl Towards {
    /// What the way left from `cell` costs at the least, `through` its label's room already or not.
    fn estimate(self, cell: Point, through: bool) -> u32 {
        let cell = Rect::new(cell.x, cell.y, 1, 1);
        let straight = STEP * apart(cell, self.target);
        match self.room.filter(|_| !through) {
            Some(room) => (STEP * (apart(cell, room) + apart(room, self.target))).min(OUT_OF_ROOM + straight),
            None => straight,
        }
    }
}

/// Steps from the nearest cell of `from` to the nearest one of `to`.
fn apart(from: Rect, to: Rect) -> u32 {
    let gap = |start: u16, length: u16, other: u16, other_length: u16| {
        u32::from(other.saturating_sub(start + length - 1)) + u32::from(start.saturating_sub(other + other_length - 1))
    };
    gap(from.x, from.width, to.x, to.width) + gap(from.y, from.height, to.y, to.height)
}

/// The smallest rectangle holding `rect` and `cell`.
fn around(rect: Rect, cell: Point) -> Rect {
    let (left, top) = (rect.x.min(cell.x), rect.y.min(cell.y));
    let (right, bottom) = ((rect.x + rect.width).max(cell.x + 1), (rect.y + rect.height).max(cell.y + 1));
    Rect::new(left, top, right - left, bottom - top)
}

/// The directions `route` arrives at and leaves the cell at `position` in.
fn directions_at(route: &Route, position: usize) -> Option<(Direction, Direction)> {
    let arriving = step_direction(*route.cells.get(position.checked_sub(1)?)?, route.cells[position]);
    let leaving = step_direction(route.cells[position], route.cells.get(position + 1).copied().unwrap_or(route.end));
    Some((arriving, leaving))
}

#[cfg(test)]
mod tests {
    use super::*;

    static NONE: BTreeSet<usize> = BTreeSet::new();

    #[test]
    fn a_bar_is_left_both_ways_across_and_a_single_cell_every_way() {
        let directions = |rect: Rect, cell: Point| sides(rect, cell).collect::<Vec<_>>();

        assert_eq!(directions(Rect::new(2, 2, 5, 1), Point::new(4, 2)), [Direction::Up, Direction::Down]);
        assert_eq!(directions(Rect::new(2, 2, 5, 1), Point::new(2, 2)), [Direction::Left]);
        assert_eq!(
            directions(Rect::new(2, 2, 1, 1), Point::new(2, 2)),
            [Direction::Up, Direction::Down, Direction::Left, Direction::Right]
        );
        assert_eq!(directions(Rect::new(2, 2, 1, 1), Point::new(2, 5)), []);
        assert_eq!(directions(Rect::new(2, 2, 5, 3), Point::new(4, 4)), [Direction::Down]);
    }

    const TOP: Rect = Rect::new(2, 0, 7, 3);
    const BOTTOM: Rect = Rect::new(2, 8, 7, 3);

    fn grid(nodes: &[Rect]) -> Grid {
        let mut grid = Grid::empty(20, 12);
        for node in nodes {
            grid.node(*node);
        }
        grid
    }

    fn search(grid: &Grid, from: Rect, to: Rect) -> Option<Route> {
        search_straight(grid, from, to, Straight::default())
    }

    fn search_straight(grid: &Grid, from: Rect, to: Rect, straight: Straight) -> Option<Route> {
        route_of(&Search { straight, ..down(grid, from, to) })
    }

    fn route_of(search: &Search<'_>) -> Option<Route> {
        search.run(&mut Budget::new(usize::MAX)).unwrap().map(|found| found.route)
    }

    /// A search from the middle of the bottom of `from` to the middle of the top of `to`.
    fn down(grid: &Grid, from: Rect, to: Rect) -> Search<'_> {
        Search {
            grid,
            edge: 0,
            from,
            to,
            exit: Join { heading: Direction::Down, cell: Point::new(from.x + from.width / 2, from.y + from.height - 1), trunk: None },
            entry: Join { heading: Direction::Down, cell: Point::new(to.x + to.width / 2, to.y), trunk: None },
            leaving: &[],
            joining: &[],
            routes: &[],
            straight: Straight::default(),
            labelled: false,
            room: None,
            held: &NONE,
            named: false,
        }
    }

    #[test]
    fn an_edge_leaves_down_the_middle_and_enters_from_the_top() {
        let route = search(&grid(&[TOP, BOTTOM]), TOP, BOTTOM).unwrap();

        assert_eq!(route.corners(), [Point::new(5, 2), Point::new(5, 7)]);
        assert_eq!((route.departure(), route.arrival(), route.end), (Direction::Down, Direction::Down, Point::new(5, 8)));
    }

    #[test]
    fn an_edge_with_tips_runs_straight_through_the_cells_next_to_both_ends() {
        let (from, to) = (Rect::new(0, 0, 5, 3), Rect::new(10, 8, 5, 3));

        let bent = search(&grid(&[from, to]), from, to).unwrap();
        let straight = search_straight(&grid(&[from, to]), from, to, Straight { from: 2, to: 2 }).unwrap();

        let column = |route: &Route, cells: Range<usize>| route.cells[cells].iter().map(|cell| cell.x).collect::<Vec<_>>();
        let last = straight.cells.len();
        assert_ne!(column(&bent, 0..3), [2, 2, 2], "{:?}", bent.cells);
        assert_eq!((column(&straight, 0..3), column(&straight, last - 2..last)), (vec![2, 2, 2], vec![12, 12]), "{:?}", straight.cells);
        assert_eq!(straight.arrival(), Direction::Down);
    }

    #[test]
    fn a_line_turns_on_its_last_cell_without_a_head_there_and_before_it_with_one() {
        let (from, to) = (Rect::new(0, 1, 5, 3), Rect::new(10, 3, 5, 3));
        let exit = Join { heading: Direction::Right, cell: Point::new(4, 2), trunk: None };
        let grid = grid(&[from, to]);

        let bare = route_of(&Search { exit, ..down(&grid, from, to) }).unwrap();
        let headed = route_of(&Search { exit, straight: Straight { from: 0, to: 1 }, ..down(&grid, from, to) }).unwrap();

        let turns_at_the_end = |route: &Route| !route.straight().any(|(cell, _)| Some(&cell) == route.cells.last());
        assert_eq!((turns_at_the_end(&bare), turns_at_the_end(&headed)), (true, false), "{:?} {:?}", bare.cells, headed.cells);
    }

    #[test]
    fn an_edge_goes_round_a_node_in_its_way() {
        let middle = Rect::new(0, 4, 12, 3);

        let route = search(&grid(&[TOP, BOTTOM, middle]), TOP, BOTTOM).unwrap();

        assert!(route.cells.iter().all(|cell| cell.x >= 12 || cell.y < 4 || cell.y > 6));
    }

    #[test]
    fn an_edge_keeps_a_cell_off_a_node_it_passes() {
        let beside = Rect::new(6, 3, 6, 5);

        let route = search(&grid(&[TOP, BOTTOM, beside]), TOP, BOTTOM).unwrap();

        assert_eq!(route.corners(), [Point::new(4, 2), Point::new(4, 7)]);
    }

    #[test]
    fn an_edge_leaving_a_side_keeps_a_free_column_beside_it_before_turning_along_it() {
        let (from, to) = (Rect::new(10, 0, 7, 5), Rect::new(13, 9, 7, 3));
        let exit = Join { heading: Direction::Right, cell: Point::new(16, 2), trunk: None };
        let entry = Join { heading: Direction::Down, cell: Point::new(17, 9), trunk: None };
        let grid = grid(&[from, to]);

        let route = route_of(&Search { exit, entry, ..down(&grid, from, to) }).unwrap();

        assert_eq!(route.corners()[..2], [Point::new(16, 2), Point::new(18, 2)]);
    }

    #[test]
    fn an_edge_crosses_a_line_only_at_a_right_angle() {
        let mut crossed = grid(&[TOP, BOTTOM]);
        crossed.fill(Rect::new(0, 5, 20, 1), Use::Line { horizontal: true });
        let mut parallel = grid(&[TOP, BOTTOM]);
        parallel.fill(Rect::new(5, 3, 1, 5), Use::Line { horizontal: false });

        let across = search(&crossed, TOP, BOTTOM).unwrap();
        let beside = search(&parallel, TOP, BOTTOM).unwrap();

        assert!(across.cells.contains(&Point::new(5, 5)));
        assert!(!beside.cells.iter().any(|cell| cell.x == 5 && (3..8).contains(&cell.y)));
    }

    #[test]
    fn an_edge_goes_out_of_its_way_through_the_room_held_for_its_label() {
        let room = Rect::new(10, 5, 4, 1);
        let mut grid = grid(&[TOP, BOTTOM]);
        grid.fill(room, Use::Kept { edge: 0, horizontal: false });

        let straight = route_of(&Search { labelled: true, ..down(&grid, TOP, BOTTOM) }).unwrap();
        let through =
            route_of(&Search { labelled: true, room: Some(room), held: &BTreeSet::from([0]), ..down(&grid, TOP, BOTTOM) }).unwrap();

        assert!(!straight.cells.iter().any(|cell| holds(room, *cell)));
        assert!(through.cells.windows(2).any(|cells| holds(room, cells[1]) && cells[0].x == cells[1].x), "{:?}", through.cells);
    }

    #[test]
    fn an_edge_goes_round_the_room_held_for_the_label_of_another() {
        let mut grid = grid(&[TOP, BOTTOM]);
        let room = Rect::new(0, 5, 10, 1);
        grid.fill(room, Use::Kept { edge: 1, horizontal: false });

        let across = route_of(&Search { labelled: true, ..down(&grid, TOP, BOTTOM) }).unwrap();
        let round = route_of(&Search { labelled: true, held: &BTreeSet::from([1]), ..down(&grid, TOP, BOTTOM) }).unwrap();

        assert!(across.cells.iter().any(|cell| holds(room, *cell)));
        assert!(!round.cells.iter().any(|cell| holds(room, *cell)));
    }

    #[test]
    fn a_target_walled_in_cannot_be_reached() {
        let mut walled = grid(&[TOP, BOTTOM]);
        walled.fill(Rect::new(0, 6, 20, 1), Use::Blocked);

        assert_eq!(search(&walled, TOP, BOTTOM), None);
    }
}
