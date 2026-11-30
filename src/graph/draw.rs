use vt_canvas::{Canvas, Corner, LineKind, Point, Rect, Symbol};

use super::Drawing;
use super::diagram::{Diagram, Edge, End, Figure, GroupKind, Head};
use super::edge_label::EndLabels;
use super::layout::Divider;
use super::route::{Route, opposite};
use super::shape;
use crate::Role;
use crate::error::{Error, MAX_CELLS};

/// Where each part goes on the routing grid.
#[derive(Debug, Clone)]
pub(super) struct Parts {
    pub(super) nodes: Vec<Rect>,
    pub(super) groups: Vec<Rect>,
    /// Where each group's title goes on its frame, a line cell and a space each side of it included.
    pub(super) titles: Vec<Rect>,
    pub(super) dividers: Vec<Divider>,
    pub(super) routes: Vec<Route>,
    pub(super) labels: Vec<Option<Rect>>,
    pub(super) end_labels: Vec<EndLabels>,
}

/// Cuts the grid down to what was drawn on it, then draws frames, nodes, edges, titles and labels, in that order:
/// an edge crossing a frame under its title passes behind it.
pub(super) fn draw(diagram: &Diagram, parts: Parts, max_width: u16) -> Result<Drawing, Error> {
    let bounds = bounds(&parts);
    let parts = moved(parts, bounds);
    if bounds.width > max_width {
        return Err(Error::TooWide { width: usize::from(bounds.width), max_width: usize::from(max_width) });
    }
    let too_large = || Error::TooLarge { width: usize::from(bounds.width), height: usize::from(bounds.height), max_cells: MAX_CELLS };
    let mut canvas = Canvas::new(bounds.width, bounds.height).map_err(|_canvas_error| too_large())?;
    for (_, rect) in diagram.groups.iter().zip(&parts.groups).filter(|(group, _)| group.kind == GroupKind::Framed) {
        canvas.frame(*rect, LineKind::Light, Corner::Rounded, Role::Group);
    }
    for divider in &parts.dividers {
        let Divider { from, to } = *divider;
        if from.y == to.y {
            canvas.horizontal(from.y, from.x, to.x, LineKind::Dashed, Role::Group);
        } else {
            canvas.vertical(from.x, from.y, to.y, LineKind::Dashed, Role::Group);
        }
    }
    for (node, rect) in diagram.nodes.iter().zip(&parts.nodes) {
        shape::draw(&mut canvas, *rect, node.figure, &node.label, &node.compartments);
    }
    for (edge, route) in diagram.edges.iter().zip(&parts.routes) {
        draw_edge(&mut canvas, edge, route);
    }
    for (_, rect) in parts.nodes.iter().enumerate().filter(|&(index, _)| lone_junction(diagram, index)) {
        canvas.symbol(Point::new(rect.x, rect.y), Symbol::Dot, Role::Node);
    }
    for (group, at) in diagram.groups.iter().zip(&parts.titles) {
        if let Some(title) = group.title.lines.first().filter(|title| !title.is_empty()) {
            canvas.text_cut(Point::new(at.x + 1, at.y), &format!(" {title} "), group.title.width + 2, Role::Group);
        }
    }
    for (edge, ends) in diagram.edges.iter().zip(&parts.end_labels) {
        for (label, rect) in [(&edge.start_label, ends.start), (&edge.end_label, ends.end)] {
            if let (Some(label), Some(rect)) = (label, rect) {
                canvas.text_cut(Point::new(rect.x, rect.y), &label.lines[0], rect.width, Role::Label);
            }
        }
    }
    for (edge, rect) in diagram.edges.iter().zip(&parts.labels) {
        if let (Some(label), Some(rect)) = (&edge.label, rect) {
            canvas.text_cut(Point::new(rect.x, rect.y), &label.lines[0], rect.width, Role::Label);
        }
    }
    Ok(Drawing { canvas, nodes: parts.nodes, groups: parts.groups, routes: parts.routes, labels: parts.labels, wrap: diagram.wrap })
}

/// Whether the node is a junction no line reaches, as every edge joining it ends on a head there: it then shows as a
/// dot, else as the lines meeting on it.
fn lone_junction(diagram: &Diagram, node: usize) -> bool {
    let line_reaches =
        |edge: &Edge| (edge.from == End::Node(node) && edge.start == Head::None) || (edge.to == End::Node(node) && edge.end == Head::None);
    diagram.nodes[node].figure == Figure::Junction && !diagram.edges.iter().any(line_reaches)
}

/// The line, then its heads: a line meets a node's border only where it draws no head there.
fn draw_edge(canvas: &mut Canvas<Role>, edge: &Edge, route: &Route) {
    let mut points = route.corners();
    if edge.end == Head::None {
        points.push(route.end);
    }
    if let (Head::Tips(_), Some(&first_out)) = (edge.start, route.cells.get(1)) {
        points[0] = first_out;
    }
    canvas.path(&points, edge.kind, Role::Edge).unwrap_or_default();
    let ends = [(edge.end, route.cells.iter().rev().copied().collect::<Vec<_>>(), route.arrival())];
    let starts = [(edge.start, route.cells.iter().skip(1).copied().collect::<Vec<_>>(), opposite(route.departure()))];
    for (head, cells, heading) in ends.into_iter().chain(starts) {
        for (&tip, &cell) in head.tips().iter().zip(&cells) {
            canvas.tip(cell, heading, tip, Role::Edge);
        }
    }
}

/// The smallest rectangle holding every part.
fn bounds(parts: &Parts) -> Rect {
    let end_labels = parts.end_labels.iter().flat_map(|ends| [ends.start, ends.end]).flatten();
    let rects = parts.nodes.iter().chain(&parts.groups).chain(parts.labels.iter().flatten()).copied().chain(end_labels);
    let cells = parts.routes.iter().flat_map(|route| route.cells.iter().copied()).map(|cell| Rect::new(cell.x, cell.y, 1, 1));
    let all: Vec<Rect> = rects.chain(cells).collect();
    let left = all.iter().map(|rect| rect.x).min().unwrap_or(0);
    let top = all.iter().map(|rect| rect.y).min().unwrap_or(0);
    let right = all.iter().map(|rect| rect.x + rect.width).max().unwrap_or(0);
    let bottom = all.iter().map(|rect| rect.y + rect.height).max().unwrap_or(0);
    Rect::new(left, top, right - left, bottom - top)
}

fn moved(parts: Parts, bounds: Rect) -> Parts {
    let point = |point: Point| Point::new(point.x - bounds.x, point.y - bounds.y);
    let rect = |rect: Rect| Rect::new(rect.x - bounds.x, rect.y - bounds.y, rect.width, rect.height);
    Parts {
        nodes: parts.nodes.into_iter().map(rect).collect(),
        groups: parts.groups.into_iter().map(rect).collect(),
        titles: parts.titles.into_iter().map(rect).collect(),
        dividers: parts.dividers.into_iter().map(|divider| Divider { from: point(divider.from), to: point(divider.to) }).collect(),
        routes: parts
            .routes
            .into_iter()
            .map(|route| Route { cells: route.cells.into_iter().map(point).collect(), end: point(route.end) })
            .collect(),
        labels: parts.labels.into_iter().map(|label| label.map(rect)).collect(),
        end_labels: parts.end_labels.into_iter().map(|ends| EndLabels { start: ends.start.map(rect), end: ends.end.map(rect) }).collect(),
    }
}
