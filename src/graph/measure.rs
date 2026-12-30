//! Exact measures of a drawing, read from where each part went rather than from its glyphs.
//!
//! Built for the scoreboard and the level C test only, behind the `measure` feature: no caller needs them.

use std::collections::HashSet;

use vt_canvas::{Canvas, Direction, GlyphSet, Point, Rect};

use super::diagram::{self, Diagram, GroupKind, Head};
use super::route::{self, Route};
use super::{Drawing, edge_label, holds, repeat};
use crate::Paint;
#[cfg(test)]
use crate::error::Error;
use crate::label::Label;

/// How a drawing is laid out, counted on its own geometry.
#[derive(Debug, Clone, PartialEq, Eq)]
#[cfg_attr(not(feature = "measure"), expect(unreachable_pub, reason = "public as the `measure` feature exports it"))]
pub struct Measures {
    /// Places where two edges cross.
    pub crossings: usize,
    /// Turns along all edges, their ends left out.
    pub bends: usize,
    /// Cells all edges cover.
    pub edge_cells: usize,
    /// Cells an edge runs through right beside the border of a node it does not join.
    pub beside_nodes: usize,
    /// Edge labels covering or touching another edge's line, or a crossing on their own.
    pub labels_on_lines: usize,
    /// Edge labels across their own vertical line with the line under their first or last cell.
    pub labels_off_centre: usize,
    /// Edge labels standing only on or beside a line their edge shares with one between other blocks: they read as
    /// naming both.
    pub labels_shared: usize,
    /// Pairs of arrows into one side of a node standing at most two cells apart, instead of meeting on one cell.
    pub crowded_arrows: usize,
    /// Pairs of edges leaving one side of a node from cells right next to each other, instead of from one cell or
    /// with a free cell between them.
    pub crowded_exits: usize,
    /// Cells where an edge runs right beside another edge into the same block, the same way, instead of on one line
    /// with it.
    pub parallel_runs: usize,
    /// Level C invariants the drawing breaks, one line each.
    pub violations: Vec<String>,
}

/// The measures of `drawing`, `diagram` drawn as it was wrapped.
pub(crate) fn measures(diagram: &Diagram, drawing: &Drawing) -> Measures {
    let diagram = &repeat::as_drawn(diagram, drawing);
    Measures {
        crossings: route::crossings(&drawing.routes),
        bends: bends(drawing),
        edge_cells: drawing.routes.iter().flat_map(|route| &route.cells).collect::<HashSet<_>>().len(),
        beside_nodes: beside_nodes(diagram, drawing),
        labels_on_lines: labels_on_lines(drawing),
        labels_off_centre: labels_off_centre(drawing),
        labels_shared: labels_shared(diagram, drawing),
        crowded_arrows: crowded_arrows(diagram, drawing),
        crowded_exits: crowded_exits(diagram, drawing),
        parallel_runs: parallel_runs(diagram, drawing),
        violations: violations(diagram, drawing),
    }
}

/// Turns along every route, one shared by the routes of a trunk counted once.
fn bends(drawing: &Drawing) -> usize {
    let turns = |route: &Route| {
        route
            .cells
            .windows(3)
            .filter(|cells| (cells[0].x == cells[1].x) != (cells[1].x == cells[2].x))
            .map(<[Point]>::to_vec)
            .collect::<Vec<_>>()
    };
    drawing.routes.iter().flat_map(turns).collect::<HashSet<_>>().len()
}

/// Cells a route runs straight through with a node it does not join right beside it: its line reads as a second
/// border of that node.
fn beside_nodes(diagram: &Diagram, drawing: &Drawing) -> usize {
    let rect = |end| match end {
        diagram::End::Node(index) => drawing.nodes[index],
        diagram::End::Group(index) => drawing.groups[index],
    };
    let mut cells = HashSet::new();
    for (edge, route) in diagram.edges.iter().zip(&drawing.routes) {
        let ends = [rect(edge.from), rect(edge.to)];
        let hugs = |near: Point| drawing.nodes.iter().any(|node| holds(*node, near) && !ends.contains(node));
        cells.extend(route.straight().filter(|&run| across(run).any(hugs)).map(|(cell, _)| cell));
    }
    cells.len()
}

/// Labels covering or touching another edge's line: a cell of it beside or under the label, or a crossing on the
/// label's own line.
fn labels_on_lines(drawing: &Drawing) -> usize {
    let placed = drawing.labels.iter().enumerate().filter_map(|(index, label)| Some((index, (*label)?)));
    placed.filter(|&(index, label)| touches_another_line(drawing, index, label)).count()
}

fn touches_another_line(drawing: &Drawing, index: usize, label: Rect) -> bool {
    let own = &drawing.routes[index];
    let own_straight: HashSet<(Point, bool)> = own.straight().collect();
    let crosses_own =
        |route: &Route, cell: Point| route.straight().any(|(at, sideways)| at == cell && own_straight.contains(&(cell, !sideways)));
    let others = drawing.routes.iter().enumerate().filter(|&(other, _)| other != index).map(|(_, route)| route);
    let with_side_cells = Rect::new(label.x.saturating_sub(1), label.y, label.width + 1 + u16::from(label.x > 0), 1);
    others
        .flat_map(|route| route.cells.iter().map(move |&cell| (route, cell)))
        .any(|(route, cell)| holds(with_side_cells, cell) && (!own.cells.contains(&cell) || crosses_own(route, cell)))
}

/// Labels at least 3 cells wide standing across their own vertical line with the line under their first or last
/// cell: the label reads as cut off its edge.
fn labels_off_centre(drawing: &Drawing) -> usize {
    let off_centre = |label: Rect, route: &Route| {
        let at_an_end =
            |(cell, sideways): (Point, bool)| !sideways && holds(label, cell) && (cell.x == label.x || cell.x == label.x + label.width - 1);
        label.width >= 3 && route.straight().any(at_an_end)
    };
    drawing.labels.iter().zip(&drawing.routes).filter(|&(label, route)| label.is_some_and(|label| off_centre(label, route))).count()
}

fn labels_shared(diagram: &Diagram, drawing: &Drawing) -> usize {
    edge_label::lost(diagram, &drawing.routes, &drawing.labels).into_iter().filter(|&edge| drawing.labels[edge].is_some()).count()
}

/// Pairs of heads going into one node the same way from cells at most two apart, not on the same cell: they read
/// as one edge drawn twice.
fn crowded_arrows(diagram: &Diagram, drawing: &Drawing) -> usize {
    let with_head = diagram.edges.iter().zip(&drawing.routes).filter(|(edge, _)| edge.end != Head::None);
    let arrows =
        with_head.filter_map(|(edge, route)| Some(SideCell { block: edge.to, heading: route.arrival(), cell: *route.cells.last()? }));
    crowded(arrows, 2)
}

/// Pairs of edges leaving one node the same way from cells right next to each other, not from the same cell: they
/// read as one thick line.
fn crowded_exits(diagram: &Diagram, drawing: &Drawing) -> usize {
    let exits = diagram
        .edges
        .iter()
        .zip(&drawing.routes)
        .filter_map(|(edge, route)| Some(SideCell { block: edge.from, heading: route.departure(), cell: *route.cells.first()? }));
    crowded(exits, 1)
}

/// Pairs of `cells` on one side of one block at most `within` cells apart; those on one cell count once.
fn crowded(cells: impl Iterator<Item = SideCell>, within: u16) -> usize {
    let mut distinct: Vec<SideCell> = Vec::new();
    for cell in cells {
        if !distinct.contains(&cell) {
            distinct.push(cell);
        }
    }
    let close = |first: &SideCell, second: &SideCell| {
        (first.block, first.heading) == (second.block, second.heading)
            && first.cell.x.abs_diff(second.cell.x) + first.cell.y.abs_diff(second.cell.y) <= within
    };
    distinct.iter().enumerate().map(|(index, first)| distinct[index + 1..].iter().filter(|second| close(first, second)).count()).sum()
}

/// Cells an edge runs straight through with another edge into the same block running straight the same way right
/// beside it: two lines that could have met read as two ways in.
fn parallel_runs(diagram: &Diagram, drawing: &Drawing) -> usize {
    let straight: Vec<HashSet<(Point, bool)>> = drawing.routes.iter().map(|route| route.straight().collect()).collect();
    let mut cells = HashSet::new();
    for (index, (edge, own)) in diagram.edges.iter().zip(&straight).enumerate() {
        let same_block = |other: &usize| *other != index && diagram.edges[*other].to == edge.to;
        let others_runs: HashSet<&(Point, bool)> =
            (0..straight.len()).filter(same_block).flat_map(|other| &straight[other]).filter(|run| !own.contains(run)).collect();
        let beside_another = |run: &&(Point, bool)| across(**run).any(|near| others_runs.contains(&(near, run.1)));
        cells.extend(own.iter().filter(beside_another).map(|(cell, _)| *cell));
    }
    cells.len()
}

/// The cells on each side of a straight run's `cell`, across the way it runs.
fn across((cell, sideways): (Point, bool)) -> impl Iterator<Item = Point> {
    let offsets = if sideways { [(0, -1), (0, 1)] } else { [(-1, 0), (1, 0)] };
    offsets.into_iter().filter_map(move |(x, y)| Some(Point::new(cell.x.checked_add_signed(x)?, cell.y.checked_add_signed(y)?)))
}

/// The cell an edge leaves or joins a block through, and the way it goes there.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct SideCell {
    block: diagram::End,
    heading: Direction,
    cell: Point,
}

pub(crate) fn rows(canvas: &Canvas<Paint>) -> Vec<String> {
    canvas.lines(GlyphSet::Unicode).collect()
}

/// The runs drawn with an emphasis, in reading order, spelt as Markdown: `**bold**`, `*italic*`, `***both***`,
/// `~~struck through~~`, and `<u>underlined</u>` around the rest.
#[cfg(test)]
pub(crate) fn emphasized(canvas: &Canvas<Paint>) -> Vec<String> {
    let runs = canvas.rows(GlyphSet::Unicode).flatten().filter(|run| run.emphasis != vt_canvas::Emphasis::default());
    runs.map(|run| {
        let stars = "*".repeat(usize::from(run.emphasis.is_italic()) + 2 * usize::from(run.emphasis.is_bold()));
        let struck = if run.emphasis.is_strikethrough() { "~~" } else { "" };
        let spelt = format!("{struck}{stars}{}{stars}{struck}", run.text);
        if run.emphasis.is_underline() { format!("<u>{spelt}</u>") } else { spelt }
    })
    .collect()
}

/// The runs drawn in the code role, in reading order, spelt between backticks.
#[cfg(test)]
pub(crate) fn in_code(canvas: &Canvas<Paint>) -> Vec<String> {
    let runs = canvas.rows(GlyphSet::Unicode).flatten().filter(|run| run.role.role == crate::Role::Code);
    runs.map(|run| format!("`{}`", run.text)).collect()
}

/// The level C violations of each of `sources`, by its name, drawn within `max_width` columns; panics on one not read,
/// not drawn, or wider.
#[cfg(test)]
pub(crate) fn violations_of(
    sources: impl IntoIterator<Item = (String, String)>,
    max_width: u16,
    read: impl Fn(&str) -> Result<Diagram, Error>,
    render: impl Fn(&str, u16) -> Result<Drawing, Error>,
) -> Vec<String> {
    let mut found = Vec::new();
    for (name, source) in sources {
        let drawing = render(&source, max_width).unwrap_or_else(|error| panic!("{name}: {error}"));
        assert!(rows(&drawing.canvas).iter().all(|row| vt_canvas::text_width(row) <= usize::from(max_width)), "{name}");
        let diagram = read(&source).unwrap().wrapped(drawing.wrap);
        found.extend(violations(&diagram, &drawing).into_iter().map(|found| format!("{name}: {found}")));
    }
    found
}

/// The text of `rect`'s first row as drawn.
fn text_at(rows: &[String], rect: Rect) -> String {
    rows[usize::from(rect.y)].chars().skip(usize::from(rect.x)).take(usize::from(rect.width)).collect()
}

/// Whether each line of `label` is drawn whole on its row of `rect`.
fn label_drawn(rows: &[String], rect: Rect, label: &Label) -> bool {
    (rect.y..).zip(&label.lines).all(|(y, line)| text_at(rows, Rect::new(rect.x, y, rect.width, 1)).trim_end() == line)
}

fn inside(inner: Rect, outer: Rect) -> bool {
    outer.x < inner.x
        && outer.y < inner.y
        && inner.x + inner.width < outer.x + outer.width
        && inner.y + inner.height < outer.y + outer.height
}

/// Whether `group`, drawn on `outer`, holds `inner`: inside its frame, or within its sides when it has none.
fn held(diagram: &Diagram, group: usize, inner: Rect, outer: Rect) -> bool {
    if diagram.groups[group].kind == GroupKind::Framed {
        return inside(inner, outer);
    }
    outer.x <= inner.x
        && outer.y <= inner.y
        && inner.x + inner.width <= outer.x + outer.width
        && inner.y + inner.height <= outer.y + outer.height
}

fn disjoint(first: Rect, second: Rect) -> bool {
    first.x + first.width <= second.x
        || second.x + second.width <= first.x
        || first.y + first.height <= second.y
        || second.y + second.height <= first.y
}

/// Level C: every node and label drawn whole, every edge joining both its ends, nothing on top of anything else.
pub(crate) fn violations(diagram: &Diagram, drawing: &Drawing) -> Vec<String> {
    let diagram = &repeat::as_drawn(diagram, drawing);
    let rows = rows(&drawing.canvas);
    let rect = |end| match end {
        diagram::End::Node(index) => drawing.nodes[index],
        diagram::End::Group(index) => drawing.groups[index],
    };
    let mut found = Vec::new();
    for (index, (node, &node_rect)) in diagram.nodes.iter().zip(&drawing.nodes).enumerate() {
        let drawn: String =
            (node_rect.y..node_rect.y + node_rect.height).map(|y| text_at(&rows, Rect::new(node_rect.x, y, node_rect.width, 1))).collect();
        let lines = node.label.lines.iter().chain(node.compartments.iter().flat_map(|compartment| &compartment.lines));
        let missing = lines.filter(|line| !drawn.contains(line.as_str())).count();
        if missing > 0 {
            found.push(format!("node {} has {missing} label lines not drawn whole", node.id));
        }
        if let Some(group) = node.group.filter(|&group| !held(diagram, group, node_rect, drawing.groups[group])) {
            found.push(format!("node {} is outside its group {}", node.id, diagram.groups[group].id));
        }
        for (other, &other_rect) in drawing.nodes.iter().enumerate().skip(index + 1) {
            if !disjoint(node_rect, other_rect) {
                found.push(format!("node {} overlaps node {}", node.id, diagram.nodes[other].id));
            }
        }
    }
    for (group, &group_rect) in diagram.groups.iter().zip(&drawing.groups) {
        if let Some(parent) = group.parent.filter(|&parent| !held(diagram, parent, group_rect, drawing.groups[parent])) {
            found.push(format!("group {} is outside its parent {}", group.id, diagram.groups[parent].id));
        }
    }
    for (index, (edge, route)) in diagram.edges.iter().zip(&drawing.routes).enumerate() {
        let name = format!("edge {index} {} → {}", diagram.name(edge.from), diagram.name(edge.to));
        let (from, to) = (rect(edge.from), rect(edge.to));
        let (Some(&first), Some(&last)) = (route.cells.first(), route.cells.last()) else {
            found.push(format!("{name} has no cells"));
            continue;
        };
        let interior = Rect::new(from.x + 1, from.y + 1, from.width.saturating_sub(2), from.height.saturating_sub(2));
        if !holds(from, first) || holds(interior, first) {
            found.push(format!("{name} does not leave from its source's border"));
        }
        if !holds(to, route.end) || last.x.abs_diff(route.end.x) + last.y.abs_diff(route.end.y) != 1 {
            found.push(format!("{name} does not reach its target's border"));
        }
        if [edge.start, edge.end].into_iter().zip(turned_at_the_ends(route)).any(|(head, turned)| head != Head::None && turned) {
            found.push(format!("{name} has a head where its line turns"));
        }
        for cell in &route.cells[1..] {
            if let Some(node) = drawing.nodes.iter().position(|&node_rect| holds(node_rect, *cell)) {
                found.push(format!("{name} runs through node {}", diagram.nodes[node].id));
            }
        }
        match (&edge.label, drawing.labels[index]) {
            (Some(label), Some(label_rect)) if !label_drawn(&rows, label_rect, label) => {
                found.push(format!("{name} label is not drawn whole"));
            }
            (Some(_), None) => found.push(format!("{name} label found no room")),
            _ => {}
        }
    }
    let labels: Vec<Rect> = drawing.labels.iter().flatten().copied().collect();
    for (index, &label) in labels.iter().enumerate() {
        let frames = diagram.groups.iter().zip(&drawing.groups).filter(|(group, _)| group.kind == GroupKind::Framed).map(|(_, rect)| rect);
        let on_node = drawing.nodes.iter().chain(frames).any(|&rect| !disjoint(label, rect) && !inside(label, rect));
        if on_node || labels[index + 1..].iter().any(|&other| !disjoint(label, other)) {
            found.push(format!("the label at ({}, {}) overlaps a node, a frame or a label", label.x, label.y));
        }
    }
    found
}

/// Whether `route` turns on its first cell outside its source, and on its last before its target.
fn turned_at_the_ends(route: &Route) -> [bool; 2] {
    let straight: HashSet<Point> = route.straight().map(|(cell, _)| cell).collect();
    [route.cells.get(1), route.cells.get(1..).and_then(<[Point]>::last)].map(|cell| cell.is_some_and(|cell| !straight.contains(cell)))
}

#[cfg(test)]
mod tests {
    use vt_canvas::{Point, Rect};

    use super::{crowded_arrows, crowded_exits, labels_off_centre, labels_on_lines, parallel_runs, violations};
    use crate::flowchart::{measure, read_source, render};

    #[test]
    fn a_head_where_its_line_turns_is_a_violation_and_a_line_without_one_is_not() {
        let turned = |source: &str| {
            let mut drawing = render(source, 80).unwrap();
            let last = *drawing.routes[0].cells.last().unwrap();
            let beside = Point::new(last.x + 1, last.y);
            let before = drawing.routes[0].cells.len() - 2;
            drawing.routes[0].cells[before] = beside;
            violations(&read_source(source).unwrap(), &drawing)
        };

        assert_eq!(turned("flowchart TB\n  A --> B"), ["edge 0 A → B has a head where its line turns"]);
        assert_eq!(turned("flowchart TB\n  A --- B"), Vec::<String>::new());
    }

    #[test]
    fn a_label_over_the_line_of_another_edge_is_counted() {
        let mut drawing = render("flowchart LR\n  A -->|go| B\n  C --> D", 80).unwrap();
        let other = drawing.routes[1].cells[1];

        let apart = labels_on_lines(&drawing);
        drawing.labels[0] = Some(Rect::new(other.x, other.y, 2, 1));

        assert_eq!((apart, labels_on_lines(&drawing)), (0, 1));
    }

    #[test]
    fn a_label_with_its_vertical_line_under_its_first_cell_is_off_centre() {
        let mut drawing = render("flowchart TB\n  A -->|go| B", 80).unwrap();
        let line = drawing.routes[0].cells[1];

        drawing.labels[0] = Some(Rect::new(line.x - 1, line.y, 3, 1));
        let centred = labels_off_centre(&drawing);
        drawing.labels[0] = Some(Rect::new(line.x, line.y, 3, 1));

        assert_eq!((centred, labels_off_centre(&drawing)), (0, 1));
    }

    #[test]
    fn arrows_into_one_side_two_cells_apart_are_crowded_and_arrows_on_one_cell_are_not() {
        let source = "flowchart TB\n  A --> C\n  B -.-> C";
        let diagram = read_source(source).unwrap();
        let mut drawing = render(source, 80).unwrap();

        let apart = crowded_arrows(&diagram, &drawing);
        drawing.routes[1] = drawing.routes[0].clone();

        assert_eq!((apart, crowded_arrows(&diagram, &drawing)), (1, 0));
    }

    #[test]
    fn exits_from_one_side_right_next_to_each_other_are_crowded_and_exits_two_apart_or_on_one_cell_are_not() {
        let source = "flowchart TB\n  A[Start here] --> B\n  A -.-> C";
        let diagram = read_source(source).unwrap();
        let mut drawing = render(source, 80).unwrap();
        let next_to_the_first = |cell: &Point| Point::new(cell.x + 1, cell.y);

        let apart = crowded_exits(&diagram, &drawing);
        drawing.routes[1].cells = drawing.routes[0].cells.iter().map(next_to_the_first).collect();
        let next_to = crowded_exits(&diagram, &drawing);
        drawing.routes[1] = drawing.routes[0].clone();

        assert_eq!((apart, next_to, crowded_exits(&diagram, &drawing)), (0, 1, 0));
    }

    #[test]
    fn lines_without_a_head_into_one_side_are_not_crowded() {
        let source = "flowchart TB\n  A --- C\n  B -.- C";

        assert_eq!(crowded_arrows(&read_source(source).unwrap(), &render(source, 80).unwrap()), 0);
    }

    #[test]
    fn edges_into_one_block_apart_run_side_by_side_nowhere_and_right_beside_each_other_on_every_cell() {
        let source = "flowchart TB\n  A --> B\n  A -.-> B";
        let diagram = read_source(source).unwrap();
        let mut drawing = render(source, 80).unwrap();

        let before = parallel_runs(&diagram, &drawing);
        let beside = |cell: &Point| Point::new(cell.x + 1, cell.y);
        drawing.routes[1].cells = drawing.routes[0].cells.iter().map(beside).collect();
        drawing.routes[1].end = beside(&drawing.routes[0].end);

        assert_eq!((before, parallel_runs(&diagram, &drawing)), (0, 2 * drawing.routes[0].straight().count()));
    }

    #[test]
    fn edges_crossing_each_other_are_counted_once_each() {
        assert_eq!(measure(include_str!("../../tests/spike/cached.mmd"), 400).unwrap().crossings, 1);
    }

    #[test]
    fn an_edge_crossing_a_frame_is_not_a_crossing() {
        let source = include_str!("../../corpus/flowchart/docs--config-theming--L155.mmd");

        assert_eq!(measure(source, 400).unwrap().crossings, 0);
    }

    #[test]
    fn a_straight_edge_has_no_bend_and_each_edge_round_two_corners_has_two() {
        let straight = measure("flowchart TB\n  A --> B", 80).unwrap();
        let cornered = measure("flowchart TB\n  A --> B & C", 80).unwrap();

        assert_eq!((straight.bends, straight.edge_cells, straight.violations.len()), (0, 4, 0));
        assert_eq!(cornered.bends, 4);
    }

    #[test]
    fn an_edge_running_beside_a_node_it_does_not_join_counts_each_cell_beside_it() {
        let apart = measure("flowchart TB\n  A --> B", 80).unwrap();
        let beside = measure("flowchart TB\n  A & B --> C & D", 80).unwrap();

        assert_eq!((apart.beside_nodes, beside.beside_nodes), (0, 3));
    }
}
