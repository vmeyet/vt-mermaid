//! Edges as right-angled paths on the grid: a cheapest-path search that pays for each bend and crossing.

mod grid;
mod search;
mod trunk;

use std::collections::{BTreeSet, HashSet};

use vt_canvas::{Direction, Point, Rect};

pub(super) use self::grid::{Grid, Use};
use self::search::{Found, Search};
use self::trunk::Trunks;
use super::budget::Budget;
use super::diagram::{Diagram, Edge, End};
use super::layout::Placement;
use super::port::{self, Join, Joins};
use crate::cell::cell;
use crate::error::Error;

/// Times the edges are routed again, the edge left without a path going first.
const RETRIES: usize = 3;

/// An edge's cells, from the border cell it leaves its source through to the cell its arrow goes on.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Route {
    pub(super) cells: Vec<Point>,
    /// The target's border cell next to the last cell.
    pub(super) end: Point,
}

impl Route {
    /// The direction the arrow points: from the last cell into the target.
    pub(super) fn arrival(&self) -> Direction {
        step_direction(self.cells.last().copied().unwrap_or(self.end), self.end)
    }

    /// The direction the edge leaves its source in.
    pub(super) fn departure(&self) -> Direction {
        match self.cells.as_slice() {
            [first, second, ..] => step_direction(*first, *second),
            _ => self.arrival(),
        }
    }

    /// The corners of the path: its ends and every cell where it turns.
    pub(super) fn corners(&self) -> Vec<Point> {
        let first = self.cells.first().copied();
        let last = self.cells.last().copied().filter(|_| self.cells.len() > 1);
        first.into_iter().chain(self.turns()).chain(last).collect()
    }

    /// The cells where the path turns.
    pub(super) fn turns(&self) -> impl Iterator<Item = Point> + '_ {
        self.cells.windows(3).filter(|cells| step_direction(cells[0], cells[1]) != step_direction(cells[1], cells[2])).map(|cells| cells[1])
    }

    /// The cells the path runs straight through, each with whether it runs sideways there.
    pub(super) fn straight(&self) -> impl Iterator<Item = (Point, bool)> + '_ {
        let after = self.cells.iter().skip(1).chain([&self.end]);
        self.cells
            .windows(2)
            .zip(after.skip(1))
            .filter(|(cells, after)| step_direction(cells[0], cells[1]) == step_direction(cells[1], **after))
            .map(|(cells, _)| (cells[1], cells[0].y == cells[1].y))
    }
}

/// Cells one route runs straight through sideways and another up or down: routes sharing a trunk run the same way.
pub(super) fn crossings(routes: &[Route]) -> usize {
    let straight = |sideways: bool| -> HashSet<Point> {
        routes.iter().flat_map(Route::straight).filter(|&(_, runs_sideways)| runs_sideways == sideways).map(|(cell, _)| cell).collect()
    };
    straight(true).intersection(&straight(false)).count()
}

/// Every edge's route, the grid they leave, for the labels, and where each group's title goes on its frame.
#[derive(Debug, Clone)]
pub(super) struct Routed {
    pub(super) routes: Vec<Route>,
    pub(super) grid: Grid,
    /// The cells of each frame's top side its title takes, the room around it included.
    pub(super) titles: Vec<Rect>,
}

/// Routes every edge, those between close blocks first, so the others go round what these already drew; an edge
/// left without a path goes first on another try; refused once the searches spend the budget.
///
/// The edges in `held` run through the room kept for their label, and the others keep off that room.
pub(super) fn route(diagram: &Diagram, placement: &Placement, held: &BTreeSet<usize>, budget: &mut Budget) -> Result<Routed, Error> {
    let joins = port::joins(diagram, placement);
    let titles = titles(diagram, placement, &joins);
    let empty = Grid::new(diagram, placement, &titles);
    let mut order = nearest_first(diagram, placement);
    order.retain(|&index| placement.loops[index].is_none());
    let mut stuck = None;
    for _ in 0..=RETRIES {
        if let Some(stuck) = stuck {
            order = std::iter::once(stuck).chain(order.into_iter().filter(|&index| index != stuck)).collect();
        }
        match laid(diagram, placement, held, &joins, &empty, &order, budget)? {
            Ok((routes, grid)) => return Ok(Routed { routes, grid, titles }),
            Err(index) if stuck == Some(index) => break,
            Err(index) => stuck = Some(index),
        }
    }
    let edge = stuck.map(|index| &diagram.edges[index]);
    let name = |end: Option<End>| end.map_or_else(String::new, |end| diagram.name(end).to_owned());
    Err(Error::Unroutable { from: name(edge.map(|edge| edge.from)), to: name(edge.map(|edge| edge.to)) })
}

/// The edges, those between close blocks first.
fn nearest_first(diagram: &Diagram, placement: &Placement) -> Vec<usize> {
    let rect = |end: End| match end {
        End::Node(index) => placement.nodes[index],
        End::Group(index) => placement.groups[index],
    };
    let mut order: Vec<usize> = (0..diagram.edges.len()).collect();
    order.sort_by_key(|&index| distance(rect(diagram.edges[index].from), rect(diagram.edges[index].to)));
    order
}

/// Every edge's route, the loops' laid out already and the others' searched in `order` on `empty`, and the grid they
/// leave; else the first edge left without a path; refused once the searches spend the budget.
fn laid(
    diagram: &Diagram,
    placement: &Placement,
    held: &BTreeSet<usize>,
    joins: &[Joins],
    empty: &Grid,
    order: &[usize],
    budget: &mut Budget,
) -> Result<Result<(Vec<Route>, Grid), usize>, Error> {
    let rect = |end: End| match end {
        End::Node(index) => placement.nodes[index],
        End::Group(index) => placement.groups[index],
    };
    let mut grid = empty.clone();
    let mut trunks = Trunks::default();
    let mut routes: Vec<Option<Route>> = placement.loops.iter().map(|round| Some(round.as_ref()?.route.clone())).collect();
    for &index in order {
        let edge = &diagram.edges[index];
        let twin = (0..routes.len()).find(|&other| routes[other].is_some() && twins(diagram, joins, index, other));
        let room = placement.labels[index].filter(|_| held.contains(&index));
        let search = Search {
            grid: &grid,
            edge: cell(index),
            from: rect(edge.from),
            to: rect(edge.to),
            exit: joins[index].exit,
            entry: joins[index].entry,
            leaving: &trunks.ways_off(joins[index].exit.trunk),
            joining: &trunks.ways_in(joins[index].entry.trunk),
            routes: &routes,
            straight: Straight::of(edge),
            labelled: edge.label.is_some(),
            room,
            held,
            named: placement.sides[index].is_some(),
        };
        let shared = twin.and_then(|twin| routes[twin].clone()).map(|route| Found { route, own: 0..0, left: None, joined: None });
        let found = match shared {
            Some(found) => found,
            None => match search.run(budget)? {
                Some(found) => found,
                None => return Ok(Err(index)),
            },
        };
        grid.add(&found.route, &found.own, Straight::of(edge));
        trunks.add(index, &found, joins[index], room);
        routes[index] = Some(found.route);
    }
    Ok(Ok((routes.into_iter().flatten().collect(), grid)))
}

/// Whether two edges join the same blocks and share a trunk at both ends: they are then one line all the way.
fn twins(diagram: &Diagram, joins: &[Joins], edge: usize, other: usize) -> bool {
    let (ends, other_ends) = (&diagram.edges[edge], &diagram.edges[other]);
    let same_trunk = |join: Join, other: Join| join.trunk.is_some() && join.trunk == other.trunk;
    (ends.from, ends.to) == (other_ends.from, other_ends.to)
        && same_trunk(joins[edge].exit, joins[other].exit)
        && same_trunk(joins[edge].entry, joins[other].entry)
}

/// Cells a title takes on its frame besides its text, the most first: a space and a line cell each side, or only a space.
const ROOM_AROUND_A_TITLE: [u16; 2] = [4, 2];

/// Where each group's title goes on the top side of its frame: after the corner, or further along when an edge is
/// best drawn straight down through there into a block of the group, or up out of one, with less room around it when no
/// slot between such edges is as wide.
fn titles(diagram: &Diagram, placement: &Placement, joins: &[Joins]) -> Vec<Rect> {
    let rect = |end: End| match end {
        End::Node(index) => placement.nodes[index],
        End::Group(index) => placement.groups[index],
    };
    let within = |inner: Rect, outer: Rect| {
        outer.x < inner.x
            && outer.y < inner.y
            && inner.x + inner.width < outer.x + outer.width
            && inner.y + inner.height < outer.y + outer.height
    };
    let through_the_top = |frame: Rect| -> Vec<u16> {
        let crossing = |inside: Rect, outside: Rect, join: Join| {
            (join.cell.y == inside.y && within(inside, frame) && !within(outside, frame)).then_some(join.cell.x)
        };
        diagram
            .edges
            .iter()
            .zip(joins)
            .flat_map(|(edge, joins)| {
                let (from, to) = (rect(edge.from), rect(edge.to));
                [crossing(from, to, joins.exit), crossing(to, from, joins.entry)]
            })
            .flatten()
            .collect()
    };
    diagram
        .groups
        .iter()
        .zip(&placement.groups)
        .map(|(group, &frame)| {
            let wanted = through_the_top(frame);
            let slot = |room: u16| {
                let width = group.title.width + room;
                let free = |start: &u16| !wanted.iter().any(|x| (*start..start + width).contains(x));
                let start = (frame.x + 1..(frame.x + frame.width).saturating_sub(width)).find(free)?;
                Some(Rect::new(start, frame.y, width, 1))
            };
            let behind = || Rect::new(frame.x + 1, frame.y, group.title.width + ROOM_AROUND_A_TITLE[0], 1);
            ROOM_AROUND_A_TITLE.into_iter().find_map(slot).unwrap_or_else(behind)
        })
        .collect()
}

/// The cells next to each end an edge runs straight through, without turning or crossing, so its tips stand on a
/// straight line no other edge crosses.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
struct Straight {
    from: u16,
    to: u16,
}

impl Straight {
    fn of(edge: &Edge) -> Self {
        Self { from: edge.start.straight(), to: edge.end.straight() }
    }
}

pub(super) fn neighbour(cell: Point, direction: Direction) -> Option<Point> {
    match direction {
        Direction::Up => cell.y.checked_sub(1).map(|y| Point::new(cell.x, y)),
        Direction::Right => cell.x.checked_add(1).map(|x| Point::new(x, cell.y)),
        Direction::Down => cell.y.checked_add(1).map(|y| Point::new(cell.x, y)),
        Direction::Left => cell.x.checked_sub(1).map(|x| Point::new(x, cell.y)),
    }
}

pub(super) fn step_direction(from: Point, to: Point) -> Direction {
    if to.x > from.x {
        Direction::Right
    } else if to.x < from.x {
        Direction::Left
    } else if to.y > from.y {
        Direction::Down
    } else {
        Direction::Up
    }
}

pub(super) const fn opposite(direction: Direction) -> Direction {
    match direction {
        Direction::Up => Direction::Down,
        Direction::Right => Direction::Left,
        Direction::Down => Direction::Up,
        Direction::Left => Direction::Right,
    }
}

fn distance(from: Rect, to: Rect) -> u32 {
    let centre = |rect: Rect| (u32::from(rect.x) * 2 + u32::from(rect.width), u32::from(rect.y) * 2 + u32::from(rect.height));
    let ((x1, y1), (x2, y2)) = (centre(from), centre(to));
    x1.abs_diff(x2) + y1.abs_diff(y2)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::flowchart;
    use crate::graph::edge_label::EndLabels;
    use crate::graph::layout::{self, Fit};
    use crate::graph::{draw, measure};

    fn routed(source: &str) -> (Routed, Vec<String>) {
        let diagram = flowchart::read_source(source).unwrap();
        let placement = layout::place(&diagram, Fit::Loose);
        let routed = route(&diagram, &placement, &BTreeSet::new(), &mut Budget::new(usize::MAX)).unwrap();
        let labels = vec![None; routed.routes.len()];
        let end_labels = vec![EndLabels::default(); routed.routes.len()];
        let parts = draw::Parts {
            nodes: placement.nodes,
            groups: placement.groups,
            titles: routed.titles.clone(),
            dividers: placement.dividers,
            routes: routed.routes.clone(),
            labels,
            end_labels,
        };
        let rows = measure::rows(&draw::draw(&diagram, parts, 200).unwrap().canvas);
        (routed, rows)
    }

    #[test]
    fn edges_into_a_side_with_one_cell_meet_on_a_trunk_where_their_ways_meet() {
        let (routed, rows) = routed("flowchart LR\n  A --> D\n  B --> D\n  C --> D");

        assert_eq!(&rows[1..6], ["│ A ├─┐         ", "└───┘ │         ", "      │         ", "┌───┐ │    ┌───┐", "│ B ├─┼───►│ D │"]);
        assert_eq!(rows[9], "│ C ├─┘         ");
        assert!(routed.routes.iter().all(|route| route.end == routed.routes[0].end));
    }

    #[test]
    fn edges_out_of_a_side_with_one_cell_part_on_a_trunk_right_after_it() {
        let (routed, rows) = routed("flowchart LR\n  A --> B & C");

        assert_eq!(&rows[1..6], ["      ┌───►│ B │", "┌───┐ │    └───┘", "│ A ├─┤         ", "└───┘ │    ┌───┐", "      └───►│ C │"]);
        assert_eq!(routed.routes[0].cells[..3], routed.routes[1].cells[..3]);
    }

    #[test]
    fn edges_from_two_blocks_into_one_meet_before_it_and_draw_one_arrow() {
        let (_, rows) = routed("flowchart TB\n  A --> C\n  B --> C");

        assert_eq!(&rows[3..7], ["  │        │  ", "  └───┬────┘  ", "      ▼       ", "    ┌───┐     "]);
    }

    #[test]
    fn edges_from_blocks_side_by_side_into_one_leave_a_stub_under_each_and_meet_on_one_line() {
        let source = "flowchart TB\n  N0 --> T\n  N1 --> T\n  N2 --> T\n  N3 --> T";

        insta::assert_snapshot!(measure::rows(&crate::render(source, 60).unwrap()).join("\n"));
    }

    #[test]
    fn edges_from_blocks_one_above_another_into_one_leave_a_stub_beside_each_and_meet_on_one_line() {
        let source = "flowchart LR\n  N0 --> T\n  N1 --> T\n  N2 --> T\n  N3 --> T";

        insta::assert_snapshot!(measure::rows(&crate::render(source, 60).unwrap()).join("\n"));
    }

    #[test]
    fn twin_edges_sharing_a_trunk_at_both_ends_are_one_line() {
        let (routed, _) = routed("flowchart LR\n  A --- B\n  A --- B");

        assert_eq!(routed.routes[0], routed.routes[1]);
        assert!(routed.grid.cells.contains(&Use::Trunk { horizontal: true }));
    }

    #[test]
    fn an_edge_turns_before_the_room_kept_for_its_label_and_runs_through_it() {
        let (_, rows) = routed("flowchart TB\n  A -->|a long label| B\n  A -->|another one| C");

        assert_eq!(&rows[2..6], ["       └┬─┬┘       ", "  ┌─────┘ └─────┐  ", "  │             │  ", "  ▼             ▼  "]);
    }

    #[test]
    fn a_group_title_moves_off_the_column_an_edge_comes_down_through() {
        let source = "flowchart TB\n  A --> B[A node wider than the title]\n  subgraph G [Title]\n    B\n  end";

        let (routed, rows) = routed(source);

        assert_eq!(rows[6], "╭─ Title ────────┼────────────────╮");
        assert_eq!(routed.titles, [Rect::new(4, 9, 9, 1)]);
    }

    #[test]
    fn a_title_between_two_edges_too_close_for_the_room_around_it_keeps_a_space_each_side() {
        let titled = |title: &str| {
            let source = format!(
                "flowchart TB\n  A[Source A] --> C[Target C]\n  B[Source B] --> D[Target D]\n  subgraph G [{title}]\n    C\n    D\n  end"
            );
            routed(&source).1.into_iter().find(|row| row.contains(title)).unwrap()
        };

        assert_eq!(titled("Eleven cols"), "╭──────┼─ Eleven cols ─┼───────╮");
        assert_eq!(titled("Thirteen cols"), "╭──────┼ Thirteen cols ┼───────╮");
        assert_eq!(titled("Fourteen cols."), "╭─ Fourteen cols. ─────┼───────╮");
    }

    #[test]
    fn an_edge_passes_behind_a_title_as_wide_as_its_frame() {
        let (_, rows) = routed("flowchart TB\n  A --> B\n  subgraph G [Group title]\n    B\n  end");

        assert_eq!(&rows[5..8], ["    │            ", "╭─ Group title ─╮", "│   ▼           │"]);
    }

    #[test]
    fn an_edge_left_without_a_path_goes_first_on_another_try() {
        let source =
            include_str!("../../../corpus/flowchart/e2e--platform-dev-diagrams-tmp-v12-0-0-faulty-diags-elk-legacy-preset-regression.mmd");
        let diagram = flowchart::read_source(source).unwrap().turned_upright();
        let placement = layout::place(&diagram, Fit::Packed { columns: 50 });
        let joins = port::joins(&diagram, &placement);
        let empty = Grid::new(&diagram, &placement, &titles(&diagram, &placement, &joins));

        let nearest_first = laid(
            &diagram,
            &placement,
            &BTreeSet::new(),
            &joins,
            &empty,
            &nearest_first(&diagram, &placement),
            &mut Budget::new(usize::MAX),
        );

        assert!(matches!(nearest_first, Ok(Err(_))));
        assert!(route(&diagram, &placement, &BTreeSet::new(), &mut Budget::new(usize::MAX)).is_ok());
    }

    #[test]
    fn routing_past_the_budget_is_refused() {
        let diagram = flowchart::read_source("flowchart TB\n  A --> B").unwrap();
        let placement = layout::place(&diagram, Fit::Loose);

        assert!(matches!(route(&diagram, &placement, &BTreeSet::new(), &mut Budget::new(3)), Err(Error::TooComplex)));
    }

    #[test]
    fn an_edge_to_a_group_joins_its_frame_under_the_title() {
        let (_, rows) = routed("flowchart TB\n  A --> G\n  subgraph G [Group title]\n    B\n  end");

        assert_eq!(&rows[4..7], ["        │        ", "        ▼        ", "╭─ Group title ─╮"]);
    }
}
