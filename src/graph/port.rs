//! Where each edge best leaves its source and joins its target: the side it names, else the side facing the other end,
//! and a cell of that side for each edge, in the order of where they go, so edges of one side neither cross nor crowd
//! the middle.

use std::collections::BTreeMap;
use std::ops::Range;

use vt_canvas::{Direction, Point, Rect};

use super::diagram::{Diagram, End, Head};
use super::layout::Placement;
use super::route::opposite;

/// A border cell an edge goes through and the direction it travels there.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct Join {
    pub(super) heading: Direction,
    pub(super) cell: Point,
    /// The trunk the edge shares with the other edges through this cell, when its side has no room for each.
    pub(super) trunk: Option<u16>,
}

/// The joins an edge is best drawn with; the search may settle for others at a cost.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct Joins {
    pub(super) exit: Join,
    pub(super) entry: Join,
}

/// An edge's end waiting for a cell on a side of its block.
#[derive(Debug, Clone, Copy)]
struct Waiting {
    edge: usize,
    leaves: bool,
    /// The middle of the block at the other end, along the side.
    towards: u16,
}

/// The ends on one side of a block: those waiting for a cell, and the columns of those on a line of their own.
#[derive(Debug, Clone, Default)]
struct Ends {
    waiting: Vec<Waiting>,
    lines: Vec<u16>,
}

/// The joins of every edge, in the edges' order.
pub(super) fn joins(diagram: &Diagram, placement: &Placement) -> Vec<Joins> {
    let rect = |end: End| match end {
        End::Node(index) => placement.nodes[index],
        End::Group(index) => placement.groups[index],
    };
    let mut joins: Vec<Joins> = Vec::with_capacity(diagram.edges.len());
    let mut sides: BTreeMap<(usize, usize, usize), Ends> = BTreeMap::new();
    for (index, edge) in diagram.edges.iter().enumerate() {
        let (from, to) = (rect(edge.from), rect(edge.to));
        if let Some(round) = round_the_frame(from, to, placement.lines[index], placement.labels[index]) {
            joins.push(round);
            continue;
        }
        let flow = diagram.flow_between(edge.from, edge.to);
        let (exit, entry) = match placement.sides[index] {
            Some(sides) if edge.from == edge.to && sides.from == sides.to => {
                joins.push(looped(from, sides.from));
                continue;
            }
            Some(sides) => (sides.from, opposite(sides.to)),
            None if edge.from == edge.to => (flow, flow),
            None => (heading(from, to, flow), opposite(heading(to, from, flow))),
        };
        joins.push(Joins {
            exit: Join { heading: exit, cell: middle(from, exit), trunk: None },
            entry: Join { heading: entry, cell: middle(to, opposite(entry)), trunk: None },
        });
        if edge.from == edge.to {
            continue;
        }
        let ends = [
            (Waiting { edge: index, leaves: true, towards: along(exit, centre(to)) }, edge.from, Side { rect: from, side: exit }),
            (
                Waiting { edge: index, leaves: false, towards: along(entry, centre(from)) },
                edge.to,
                Side { rect: to, side: opposite(entry) },
            ),
        ];
        for (waiting, block, side) in ends {
            let ends = sides.entry(key(block, side.side)).or_default();
            if let Some(cell) = placement.lines[index].and_then(|line| on_the_line(line, side)) {
                ends.lines.push(cell.x);
                let join = if waiting.leaves { &mut joins[index].exit } else { &mut joins[index].entry };
                join.cell = cell;
            } else {
                ends.waiting.push(waiting);
            }
        }
    }
    let mut trunks = 0;
    for ((.., side), Ends { mut waiting, lines }) in sides {
        let side = SIDES[side];
        waiting.sort_by_key(|end| (end.towards, end.edge));
        let block = |end: &Waiting| if end.leaves { rect(diagram.edges[end.edge].from) } else { rect(diagram.edges[end.edge].to) };
        let Some(side) = waiting.first().map(block).map(|rect| Side { rect, side }) else { continue };
        let units = units(diagram, &waiting, side, placement.shares_ways);
        let towards: Vec<u16> = units.iter().map(|unit| unit.towards).collect();
        let bound_for: Vec<u16> = units.iter().map(|unit| unit.bound_for(side, placement)).collect();
        for (unit, cell) in units.iter().zip(clear_of(&lines, cells(side, &towards), &bound_for, side)) {
            let trunk = (unit.ends.len() > 1).then_some(trunks);
            trunks += u16::from(trunk.is_some());
            for end in &unit.ends {
                let join = if end.leaves { &mut joins[end.edge].exit } else { &mut joins[end.edge].entry };
                (join.cell, join.trunk) = (cell, trunk);
            }
        }
    }
    in_line_with_labels(joins, diagram, placement)
}

/// The joins of an edge between a frame and what it holds, when its `line` runs right of the frame beside its `label`:
/// through the middle of the right side of what it holds, and the frame's cell a row past the label.
fn round_the_frame(from: Rect, to: Rect, line: Option<u16>, label: Option<Rect>) -> Option<Joins> {
    let frame = if from.x < to.x { from } else { to };
    let label = label.filter(|_| line.is_some_and(|line| line >= frame.x + frame.width))?;
    let on_frame = on(Side { rect: frame, side: Direction::Right }, i32::from(label.y) - 1);
    let at = |block: Rect| if block == frame { on_frame } else { middle(block, Direction::Right) };
    let join = |heading: Direction, cell: Point| Join { heading, cell, trunk: None };
    Some(Joins { exit: join(Direction::Right, at(from)), entry: join(Direction::Left, at(to)) })
}

/// The cell of `side` on column `line`, `None` when it has none there.
fn on_the_line(line: u16, side: Side) -> Option<Point> {
    let (_, first, last) = side.room();
    let vertical = matches!(side.side, Direction::Down | Direction::Up);
    (vertical && (first..=last).contains(&i32::from(line))).then(|| on(side, i32::from(line)))
}

/// `cells` of `side`, each of a unit `bound_for` a place along it, moved off the `lines` running through it: to the
/// nearest cell on the side of the lines it is bound for, with a free one between it and the others when there is room.
fn clear_of(lines: &[u16], cells: Vec<Point>, bound_for: &[u16], side: Side) -> Vec<Point> {
    if lines.is_empty() {
        return cells;
    }
    let (_, first, last) = side.room();
    let mut taken: Vec<i32> = lines.iter().map(|&x| i32::from(x)).collect();
    let moved = cells.into_iter().zip(bound_for).map(|(cell, &bound_for)| {
        let place = i32::from(along(side.side, cell));
        let past = |candidate: i32| lines.iter().filter(|&&line| (bound_for < line) != (candidate < i32::from(line))).count();
        let crowded = |candidate: i32| taken.iter().any(|taken| taken.abs_diff(candidate) <= 1);
        let free = (first..=last).filter(|candidate| !taken.contains(candidate));
        let place = free.min_by_key(|&candidate| (past(candidate), crowded(candidate), candidate.abs_diff(place))).unwrap_or(place);
        taken.push(place);
        on(side, place)
    });
    moved.collect()
}

/// The joins of an edge leaving `rect` through `side` and coming back through it: on the cells each side of its
/// middle when it has them, else back in through the next side round, so the loop still shows.
fn looped(rect: Rect, side: Direction) -> Joins {
    let join = |heading: Direction, cell: Point| Join { heading, cell, trunk: None };
    let looping = Side { rect, side };
    let (centre, first, last) = looping.room();
    if first < centre && centre < last {
        return Joins { exit: join(side, on(looping, centre - 1)), entry: join(opposite(side), on(looping, centre + 1)) };
    }
    let next = SIDES[(SIDES.iter().position(|&known| known == side).unwrap_or(0) + 1) % SIDES.len()];
    Joins { exit: join(side, middle(rect, side)), entry: join(opposite(next), middle(rect, next)) }
}

/// The joins with those of an edge going down or up through the room kept for its label moved under that room, as
/// near its middle as the side has a free cell: labels side by side then each stand on their edge.
/// An exit keeps a free cell from the other exits of its side; one it moves past while that one goes the other way
/// moves to its other side, so the two lines do not cross.
fn in_line_with_labels(joins: Vec<Joins>, diagram: &Diagram, placement: &Placement) -> Vec<Joins> {
    let rect = |end: End| match end {
        End::Node(index) => placement.nodes[index],
        End::Group(index) => placement.groups[index],
    };
    let ends = |(edge, joins): (usize, &Joins)| {
        [EndCell { edge, leaves: true, cell: joins.exit.cell }, EndCell { edge, leaves: false, cell: joins.entry.cell }]
    };
    let mut taken: Vec<EndCell> = joins.iter().enumerate().flat_map(ends).collect();
    let mut moved = joins;
    for (index, edge) in diagram.edges.iter().enumerate() {
        let Some(room) = placement.labels[index] else { continue };
        for (block, leaves) in [(rect(edge.from), true), (rect(edge.to), false)] {
            let join = if leaves { moved[index].exit } else { moved[index].entry };
            let on_its_line = placement.lines[index] == Some(join.cell.x);
            if on_its_line || join.trunk.is_some() || matches!(join.heading, Direction::Left | Direction::Right) {
                continue;
            }
            let end = EndCell { edge: index, leaves, cell: join.cell };
            let side = block.x + 1..(block.x + block.width).saturating_sub(1);
            let others: Vec<EndCell> = taken.iter().filter(|other| other.on(side.clone(), end)).copied().collect();
            for placed in under_label(end, room, side, &others, diagram, placement) {
                taken.retain(|other| (other.edge, other.leaves) != (placed.edge, placed.leaves));
                taken.push(placed);
                if placed.leaves { moved[placed.edge].exit.cell = placed.cell } else { moved[placed.edge].entry.cell = placed.cell }
            }
        }
    }
    moved
}

/// `end` moved under `room` along `side`, with the exits it moves past while they go the other way moved to its other
/// side; none when the side has no free cell there.
fn under_label(end: EndCell, room: Rect, side: Range<u16>, others: &[EndCell], diagram: &Diagram, placement: &Placement) -> Vec<EndCell> {
    let rect = |end: End| match end {
        End::Node(index) => placement.nodes[index],
        End::Group(index) => placement.groups[index],
    };
    let middle = centre(room).x;
    let under = |label: Rect| (label.x..label.x + label.width).filter(|x| side.contains(x));
    let towards = |other: &EndCell| {
        let far = if other.leaves { diagram.edges[other.edge].to } else { diagram.edges[other.edge].from };
        let room = placement.labels[other.edge].filter(|label| under(*label).next().is_some());
        room.map_or_else(|| centre(rect(far)).x, |room| centre(room).x)
    };
    let would_cross = |other: &EndCell, x: u16| {
        let passed = (end.cell.x.min(x)..=end.cell.x.max(x)).contains(&other.cell.x);
        end.leaves && other.leaves && passed && (other.cell.x > x) != (towards(other) > middle)
    };
    let too_close = |other: &EndCell, x: u16| {
        other.cell.x == x || (end.leaves && other.leaves && other.cell.x.abs_diff(x) <= 1 && !would_cross(other, x))
    };
    let mut wanted: Vec<u16> = under(room).collect();
    wanted.sort_by_key(|x| x.abs_diff(middle));
    let Some(x) = wanted.into_iter().find(|&x| !others.iter().any(|other| too_close(other, x))) else { return Vec::new() };
    let at = |x: u16| Point::new(x, end.cell.y);
    let free = |x: &u16, moving: &EndCell| {
        side.contains(x) && !others.iter().any(|other| other.edge != moving.edge && other.cell.x.abs_diff(*x) <= 1)
    };
    let other_side = |other: &EndCell| {
        let x = if other.cell.x > x { x.checked_sub(2) } else { x.checked_add(2) };
        x.filter(|x| placement.lines[other.edge] != Some(other.cell.x) && free(x, other)).map(|x| EndCell { cell: at(x), ..*other })
    };
    let pushed = others.iter().filter(|other| would_cross(other, x)).filter_map(other_side);
    std::iter::once(EndCell { cell: at(x), ..end }).chain(pushed).collect()
}

/// The cell one end of an edge holds on a side.
#[derive(Debug, Clone, Copy)]
struct EndCell {
    edge: usize,
    leaves: bool,
    cell: Point,
}

impl EndCell {
    /// Whether this is another end than `end` on the same side, `side` its cells along.
    fn on(self, side: Range<u16>, end: Self) -> bool {
        (self.edge, self.leaves) != (end.edge, end.leaves) && self.cell.y == end.cell.y && side.contains(&self.cell.x)
    }
}

/// A side of a block.
#[derive(Debug, Clone, Copy)]
struct Side {
    rect: Rect,
    side: Direction,
}

impl Side {
    /// The middle cell along the side, then the first and the last a join may take: never a corner.
    fn room(self) -> (i32, i32, i32) {
        let Self { rect, side } = self;
        if matches!(side, Direction::Up | Direction::Down) {
            (i32::from(centre(rect).x), i32::from(rect.x) + 1, i32::from(rect.x + rect.width) - 2)
        } else {
            (i32::from(centre(rect).y), i32::from(rect.y) + 1, i32::from(rect.y + rect.height) - 2)
        }
    }
}

/// Ends given one cell: an end alone, or the ends sharing a trunk.
#[derive(Debug, Clone)]
struct Unit {
    ends: Vec<Waiting>,
    towards: u16,
}

impl Unit {
    /// Where it heads from `side`: an end alone to the room kept for its label, else towards the other ends.
    fn bound_for(&self, side: Side, placement: &Placement) -> u16 {
        let room = if let [end] = self.ends.as_slice() { placement.labels[end.edge] } else { None };
        room.map_or(self.towards, |room| along(side.side, centre(room)))
    }
}

/// Each end a unit while the side has a cell for each and the layout does not ask them to share; else the ends that draw alike, all leaving
/// or all arriving with one kind of line and head, share a unit, so they share a trunk; an edge with a head at its start shares none.
/// Ends whose head gathers (a hollow head) share a unit whatever the room.
/// Ends arriving alike side by side from different blocks share a unit whatever the room too, so their arrows are one; so do ends
/// leaving alike side by side to different blocks on a side without room to keep a free cell between them.
fn units(diagram: &Diagram, waiting: &[Waiting], side: Side, shares_ways: bool) -> Vec<Unit> {
    let alone = |end: &Waiting| Unit { ends: vec![*end], towards: end.towards };
    let towards: Vec<u16> = waiting.iter().map(|end| end.towards).collect();
    let here = |end: &Waiting| if end.leaves { diagram.edges[end.edge].start } else { diagram.edges[end.edge].end };
    let far = |end: &Waiting| if end.leaves { diagram.edges[end.edge].to } else { diagram.edges[end.edge].from };
    let shares = shares_ways || spread(side, &towards).is_none();
    let tight = shares || spread_by(side, &towards, 2).is_none();
    let alike = |end: &Waiting| {
        let edge = &diagram.edges[end.edge];
        if here(end).gathers() {
            return Some((true, end.leaves, edge.kind, here(end)));
        }
        ((tight || !end.leaves) && edge.start == Head::None).then_some((false, end.leaves, edge.kind, edge.end))
    };
    let mut units: Vec<Unit> = Vec::new();
    for end in waiting {
        let like = alike(end);
        let same = |unit: &&mut Unit| like.is_some() && alike(&unit.ends[0]) == like;
        let elsewhere = |unit: &&mut Unit| unit.ends.iter().all(|other| far(other) != far(end));
        let unit =
            if shares || here(end).gathers() { units.iter_mut().find(same) } else { units.last_mut().filter(same).filter(elsewhere) };
        match unit {
            Some(unit) => unit.ends.push(*end),
            None => units.push(alone(end)),
        }
    }
    let middle = side.room().0;
    for unit in &mut units {
        let straight = unit.ends.iter().find(|end| i32::from(end.towards) == middle);
        unit.towards = straight.unwrap_or(&unit.ends[unit.ends.len() / 2]).towards;
    }
    units.sort_by_key(|unit| unit.towards);
    units
}

const SIDES: [Direction; 4] = [Direction::Up, Direction::Right, Direction::Down, Direction::Left];

fn key(end: End, side: Direction) -> (usize, usize, usize) {
    let side = SIDES.iter().position(|&known| known == side).unwrap_or(0);
    match end {
        End::Node(index) => (0, index, side),
        End::Group(index) => (1, index, side),
    }
}

/// The way out of `rect` towards `other`: along `flow` when `other` lies wholly before or after it, else across.
fn heading(rect: Rect, other: Rect, flow: Direction) -> Direction {
    let below = other.y >= rect.y + rect.height;
    let above = other.y + other.height <= rect.y;
    let right = other.x >= rect.x + rect.width;
    let left = other.x + other.width <= rect.x;
    let down_or_up = if below || (!above && centre(other).y > centre(rect).y) { Direction::Down } else { Direction::Up };
    let sideways = if right || (!left && centre(other).x > centre(rect).x) { Direction::Right } else { Direction::Left };
    let along_the_flow = if matches!(flow, Direction::Down | Direction::Up) { below || above } else { !(right || left) };
    if along_the_flow { down_or_up } else { sideways }
}

fn centre(rect: Rect) -> Point {
    Point::new(rect.x + (rect.width - 1) / 2, rect.y + (rect.height - 1) / 2)
}

/// The coordinate of `point` that changes along a side crossed going `heading`.
fn along(heading: Direction, point: Point) -> u16 {
    if matches!(heading, Direction::Down | Direction::Up) { point.x } else { point.y }
}

/// The middle cell of the `side` of `rect`.
pub(super) fn middle(rect: Rect, side: Direction) -> Point {
    let centre = centre(rect);
    match side {
        Direction::Up => Point::new(centre.x, rect.y),
        Direction::Down => Point::new(centre.x, rect.y + rect.height - 1),
        Direction::Left => Point::new(rect.x, centre.y),
        Direction::Right => Point::new(rect.x + rect.width - 1, centre.y),
    }
}

/// A cell of the side for each unit, given in order by where it goes: the unit going straight across from the
/// middle gets the middle and the others stand on each side of it, else all are spread round the middle; two cells
/// apart while the side has room, never on a corner.
fn cells(side: Side, towards: &[u16]) -> Vec<Point> {
    let (centre, first, last) = side.room();
    let places = spread(side, towards).unwrap_or_else(|| {
        let places = spread_from(centre, towards, Spread { step: 1, straight: false });
        places.into_iter().map(|place| place.clamp(first.min(last), last.max(first))).collect()
    });
    places.into_iter().map(|place| on(side, place)).collect()
}

/// The cell of `side` at `place` along it.
fn on(side: Side, place: i32) -> Point {
    let middle = middle(side.rect, side.side);
    if matches!(side.side, Direction::Up | Direction::Down) { Point::new(cell(place), middle.y) } else { Point::new(middle.x, cell(place)) }
}

/// How units are spread along a side.
#[derive(Debug, Clone, Copy)]
struct Spread {
    /// Cells from one unit to the next.
    step: i32,
    /// Whether the unit going straight across from the middle gets the middle.
    straight: bool,
}

/// The places of the units when the side has room for each: two cells apart first, the unit going straight on the
/// middle first.
fn spread(side: Side, towards: &[u16]) -> Option<Vec<i32>> {
    spread_by(side, towards, 2).or_else(|| spread_by(side, towards, 1))
}

/// The places of the units `step` cells apart when the side has room for them, the unit going straight on the middle
/// first.
fn spread_by(side: Side, towards: &[u16], step: i32) -> Option<Vec<i32>> {
    let (middle, first, last) = side.room();
    [true, false]
        .into_iter()
        .map(|straight| spread_from(middle, towards, Spread { step, straight }))
        .find(|places| places.first().is_some_and(|&place| first <= place) && places.last().is_some_and(|&place| place <= last))
}

fn spread_from(middle: i32, towards: &[u16], spread: Spread) -> Vec<i32> {
    let count = i32::try_from(towards.len()).unwrap_or(i32::MAX);
    let straight = towards
        .iter()
        .position(|&towards| spread.straight && i32::from(towards) == middle)
        .map(|index| i32::try_from(index).unwrap_or(i32::MAX));
    let offset = |index: i32| match straight {
        Some(straight) => (index - straight) * spread.step,
        None => ((2 * index - (count - 1)) * spread.step).div_euclid(2),
    };
    (0..count).map(|index| middle + offset(index)).collect()
}

/// A place on a block's side, which lies on the grid.
fn cell(place: i32) -> u16 {
    u16::try_from(place).unwrap_or(0)
}

#[cfg(test)]
mod tests {
    use vt_canvas::Tip;

    use super::*;
    use crate::flowchart;
    use crate::graph::diagram::Sides;
    use crate::graph::layout::{self, Fit};

    const BLOCK: Rect = Rect::new(10, 10, 9, 3);

    fn joins_of(source: &str, fit: Fit) -> Vec<Joins> {
        let diagram = flowchart::read_source(source).unwrap();
        joins(&diagram, &layout::place(&diagram, fit))
    }

    #[test]
    fn edges_leave_through_the_side_facing_their_target_each_through_its_own_cell() {
        let joins = joins_of("flowchart TB\n  A[Start here] --> B & C", Fit::Loose);

        let exits: Vec<(Direction, u16, Option<u16>)> =
            joins.iter().map(|joins| (joins.exit.heading, joins.exit.cell.x, joins.exit.trunk)).collect();
        assert_eq!(exits, [(Direction::Down, 8, None), (Direction::Down, 10, None)]);
        assert!(joins.iter().all(|joins| joins.entry.heading == Direction::Down));
    }

    #[test]
    fn edges_on_a_side_without_a_cell_for_each_share_a_trunk() {
        let joins = joins_of("flowchart LR\n  A --> C\n  B --> C\n  B -.-> C", Fit::Loose);

        let entries: Vec<(Point, Option<u16>)> = joins.iter().map(|joins| (joins.entry.cell, joins.entry.trunk)).collect();
        assert_eq!(entries[0], entries[1]);
        assert!(entries[0].1.is_some() && entries[2].1.is_none());
    }

    #[test]
    fn a_layout_that_asks_edges_to_share_gives_one_trunk_to_a_side_with_room() {
        let joins = joins_of("flowchart TB\n  A[Start here] --> B & C", Fit::Folded { columns: 80 });

        assert_eq!(joins[0].exit, joins[1].exit);
        assert!(joins[0].exit.trunk.is_some());
    }

    #[test]
    fn edges_leaving_on_a_hollow_head_gather_into_one_trunk_on_a_side_with_room() {
        let mut diagram = flowchart::read_source("flowchart TB\n  A[A parent wide enough] --> B & C & D").unwrap();
        let apart = joins(&diagram, &layout::place(&diagram, Fit::Loose));
        for edge in &mut diagram.edges[..2] {
            edge.start = Head::Tips(&[Tip::Triangle]);
        }

        let gathered = joins(&diagram, &layout::place(&diagram, Fit::Loose));

        assert!(apart.iter().all(|joins| joins.exit.trunk.is_none()));
        assert_eq!(gathered[0].exit, gathered[1].exit);
        assert!(gathered[0].exit.trunk.is_some() && gathered[2].exit.trunk.is_none());
    }

    #[test]
    fn edges_arriving_alike_from_blocks_side_by_side_share_a_cell_on_a_side_with_room() {
        let joins = joins_of("flowchart TB\n  A --> C[A target wide enough]\n  B --> C", Fit::Loose);

        assert_eq!(joins[0].entry, joins[1].entry);
        assert!(joins[0].entry.trunk.is_some() && joins[0].exit.trunk.is_none());
    }

    #[test]
    fn edges_arriving_drawn_differently_keep_a_cell_each() {
        let joins = joins_of("flowchart TB\n  A --> C[A target wide enough]\n  B -.-> C", Fit::Loose);

        assert_ne!(joins[0].entry.cell, joins[1].entry.cell);
        assert!(joins.iter().all(|joins| joins.entry.trunk.is_none()));
    }

    #[test]
    fn edges_leaving_alike_on_a_side_without_room_for_a_free_cell_between_them_share_a_cell() {
        let joins = joins_of("flowchart TB\n  A --> B & C & D", Fit::Loose);

        assert!(joins.iter().all(|other| other.exit == joins[0].exit));
        assert!(joins[0].exit.trunk.is_some());
    }

    #[test]
    fn an_edge_leaving_drawn_differently_keeps_its_own_cell_beside_those_sharing_one() {
        let joins = joins_of("flowchart TB\n  A --> B & C\n  A -.-> D", Fit::Loose);

        assert_eq!(joins[0].exit, joins[1].exit);
        assert!(joins[2].exit.cell != joins[0].exit.cell && joins[2].exit.trunk.is_none());
    }

    #[test]
    fn an_exit_moved_under_its_label_sends_one_it_passes_going_the_other_way_to_its_far_side() {
        let joins = joins_of(include_str!("../../tests/spike/showcase.mmd"), Fit::Loose);

        let [rules_pass, login_needed, rule_broken] = [12, 13, 14].map(|edge| joins[edge].exit.cell.x);
        assert!(rule_broken + 2 <= rules_pass && rules_pass + 2 <= login_needed, "{joins:?}");
    }

    #[test]
    fn labelled_edges_between_two_blocks_each_join_them_in_line_with_their_label() {
        let source = "flowchart TB\n  A[A first node wide enough for all three labels] -->|label one| B[Another node just as wide as the first one]\n  A -->|label two| B\n  A -->|label three| B";
        let diagram = flowchart::read_source(source).unwrap();
        let placement = layout::place(&diagram, Fit::Loose);

        let joins = joins(&diagram, &placement);

        for (joins, room) in joins.iter().zip(&placement.labels) {
            let under = room.unwrap().x..room.unwrap().x + room.unwrap().width;
            assert!(under.contains(&joins.exit.cell.x) && joins.exit.cell.x == joins.entry.cell.x, "{joins:?} {room:?}");
        }
    }

    #[test]
    fn a_pair_of_edges_joins_both_blocks_on_its_two_lines() {
        let diagram = flowchart::read_source("flowchart TB\n  A -->|there| B\n  B -->|back| A\n  A --> C\n  B --> C").unwrap();
        let placement = layout::place(&diagram, Fit::Loose);

        let joins = joins(&diagram, &placement);

        for edge in 0..2 {
            let ends = [joins[edge].exit.cell.x, joins[edge].entry.cell.x].map(Some);
            assert_eq!(ends, [placement.lines[edge]; 2], "{joins:?}");
        }
        assert_eq!(joins[0].exit.cell.x + 2, joins[1].entry.cell.x);
    }

    #[test]
    fn an_edge_naming_its_sides_leaves_and_joins_through_them_wherever_its_target_stands() {
        let mut diagram = flowchart::read_source("flowchart TB\n  A --> B").unwrap();
        diagram.edges[0].sides = Some(Sides { from: Direction::Right, to: Direction::Right });

        let joins = joins(&diagram, &layout::place(&diagram, Fit::Loose));

        assert_eq!((joins[0].exit.heading, joins[0].entry.heading), (Direction::Right, Direction::Left));
    }

    #[test]
    fn an_edge_against_the_flow_leaves_and_arrives_against_it() {
        let joins = joins_of("flowchart TB\n  A --> B --> A", Fit::Loose);

        assert_eq!((joins[1].exit.heading, joins[1].entry.heading), (Direction::Up, Direction::Up));
    }

    #[test]
    fn a_block_wholly_after_along_the_flow_is_reached_along_it() {
        assert_eq!(heading(BLOCK, Rect::new(30, 16, 9, 3), Direction::Down), Direction::Down);
        assert_eq!(heading(BLOCK, Rect::new(30, 4, 9, 3), Direction::Down), Direction::Up);
        assert_eq!(heading(BLOCK, Rect::new(30, 16, 9, 3), Direction::Right), Direction::Right);
        assert_eq!(heading(BLOCK, Rect::new(0, 16, 9, 3), Direction::Right), Direction::Left);
    }

    #[test]
    fn a_block_beside_across_the_flow_is_reached_across_it() {
        assert_eq!(heading(BLOCK, Rect::new(30, 11, 9, 3), Direction::Down), Direction::Right);
        assert_eq!(heading(BLOCK, Rect::new(12, 20, 9, 3), Direction::Right), Direction::Down);
    }

    #[test]
    fn ends_without_one_going_straight_are_spread_round_the_middle() {
        let cells = cells(Side { rect: BLOCK, side: Direction::Down }, &[3, 30]);

        assert_eq!(cells, [Point::new(13, 12), Point::new(15, 12)]);
    }

    #[test]
    fn the_end_going_straight_gets_the_middle_and_the_others_stand_beside_it() {
        let cells = cells(Side { rect: BLOCK, side: Direction::Down }, &[3, 14, 30]);

        assert_eq!(cells, [Point::new(12, 12), Point::new(14, 12), Point::new(16, 12)]);
    }

    #[test]
    fn ends_too_many_to_stand_two_apart_stand_side_by_side_off_the_corners() {
        let cells = cells(Side { rect: BLOCK, side: Direction::Up }, &[1, 2, 3, 4, 5, 6]);

        assert_eq!(cells.iter().map(|cell| cell.x).collect::<Vec<_>>(), [11, 12, 13, 14, 15, 16]);
    }
}
