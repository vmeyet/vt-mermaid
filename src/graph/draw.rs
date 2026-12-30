use std::collections::{HashMap, HashSet};

use vt_canvas::{Canvas, Corner, LineKind, Point, Rect, Symbol, text_width};

use super::Drawing;
use super::diagram::{Diagram, Edge, Figure, GroupKind, Head};
use super::edge_label::{self, EndLabels};
use super::layout::Divider;
use super::repeat;
use super::route::Route;
use super::shape;
use crate::cell::cell;
use crate::error::{Error, MAX_CELLS};
use crate::label::Label;
use crate::style::Style;
use crate::title::{self, Title};
use crate::{Paint, Role};

/// Where each part goes on the routing grid.
#[derive(Debug, Clone)]
pub(super) struct Parts {
    pub(super) nodes: Vec<Rect>,
    pub(super) groups: Vec<Rect>,
    /// Where each group's title goes on its frame, the room around it included.
    pub(super) titles: Vec<Rect>,
    pub(super) dividers: Vec<Divider>,
    pub(super) routes: Vec<Route>,
    pub(super) labels: Vec<Option<Rect>>,
    pub(super) end_labels: Vec<EndLabels>,
}

impl Parts {
    /// The edges whose label is drawn nowhere, or where it does not tell which edge it names.
    pub(super) fn lost_labels(&self, diagram: &Diagram) -> Vec<usize> {
        edge_label::lost(diagram, &self.routes, &self.labels)
    }
}

/// Cuts the grid down to what was drawn on it, under the diagram's title, then draws frames, nodes, edges, titles
/// and labels, in that order: an edge crossing a frame under its title passes behind it.
pub(super) fn draw(diagram: &Diagram, parts: Parts, max_width: u16) -> Result<Drawing, Error> {
    let bounds = bounds(&parts);
    if bounds.width > max_width {
        return Err(Error::TooWide { width: usize::from(bounds.width), max_width: usize::from(max_width) });
    }
    let label = diagram.title.as_deref().map(|title| title::label(title, max_width, diagram.wrap.long_words));
    let title = label.as_ref().map(|label| Title::over(label, bounds, max_width));
    let parts = moved(parts, bounds, title.map_or(0, |title| title.rows));
    let (width, height) = title.map_or((bounds.width, bounds.height), |title| (title.width, bounds.height + title.rows));
    let too_large = || Error::TooLarge { width: usize::from(width), height: usize::from(height), max_cells: MAX_CELLS };
    let mut canvas = Canvas::new(width, height).map_err(|_canvas_error| too_large())?;
    if let Some(title) = title {
        title.write(&mut canvas);
    }
    for (group, rect) in diagram.groups.iter().zip(&parts.groups).filter(|(group, _)| group.kind == GroupKind::Framed) {
        canvas.frame(*rect, group.style.line_or(LineKind::Light), Corner::Rounded, group.style.lines(Role::Group));
    }
    for divider in &parts.dividers {
        let Divider { from, to } = *divider;
        if from.y == to.y {
            canvas.horizontal(from.y, from.x, to.x, LineKind::Dashed, Role::Group.into());
        } else {
            canvas.vertical(from.x, from.y, to.y, LineKind::Dashed, Role::Group.into());
        }
    }
    for (node, rect) in diagram.nodes.iter().zip(&parts.nodes) {
        shape::draw(&mut canvas, *rect, node.figure, &node.label, &node.compartments, node.style);
        if let Some(url) = &node.url {
            link_url(&mut canvas, *rect, url.as_str())?;
        }
    }
    let shared = shared_cells(&diagram.edges, &parts.routes);
    for (edge, route) in diagram.edges.iter().zip(&parts.routes) {
        draw_edge(&mut canvas, edge, route, &shared);
    }
    for (node, rect) in diagram.nodes.iter().zip(&parts.nodes).filter(|(node, _)| node.figure == Figure::Junction) {
        canvas.symbol(Point::new(rect.x, rect.y), Symbol::SmallDot, node.style.lines(Role::Node));
    }
    for (group, at) in diagram.groups.iter().zip(&parts.titles) {
        if group.title.lines.first().is_some_and(|title| !title.is_empty()) {
            let title = group.title.padded();
            let start = at.x + (at.width - title.width) / 2;
            write_first_line(&mut canvas, &title, Rect::new(start, at.y, title.width, 1), group.style.title(Role::Group));
        }
    }
    for (edge, ends) in diagram.edges.iter().zip(&parts.end_labels) {
        for (label, rect) in [(&edge.start_label, ends.start), (&edge.end_label, ends.end)] {
            if let (Some(label), Some(rect)) = (label, rect) {
                write_first_line(&mut canvas, label, rect, edge.style.text());
            }
        }
    }
    for (edge, rect) in diagram.edges.iter().zip(&parts.labels) {
        match (&edge.label, rect) {
            (Some(label), Some(rect)) if edge.times > 1 => write_counted(&mut canvas, edge, label, *rect),
            (Some(label), Some(rect)) => write_lines(&mut canvas, label, *rect, edge.style.text()),
            _ => {}
        }
    }
    Ok(Drawing { canvas, nodes: parts.nodes, groups: parts.groups, routes: parts.routes, labels: parts.labels, wrap: diagram.wrap })
}

/// Links every cell of `rect` to `url`, refused when the URL is too long; a canvas holding too many URLs leaves it
/// unlinked, which a drawing never meets, as it holds no more URLs than nodes.
fn link_url(canvas: &mut Canvas<Paint>, rect: Rect, url: &str) -> Result<(), Error> {
    match canvas.link(rect, url) {
        Err(vt_canvas::Error::UrlTooLong { length, .. }) => Err(Error::UrlTooLong { bytes: length }),
        Ok(()) | Err(_) => Ok(()),
    }
}

/// Every line of `label` from the first row of `rect` down, cut to its width.
fn write_lines(canvas: &mut Canvas<Paint>, label: &Label, rect: Rect, paint: Paint) {
    for (y, line) in (rect.y..).zip(label.styled_lines()) {
        line.write(canvas, Point::new(rect.x, y), rect.width, paint);
    }
}

/// A one-line label on the first row of `rect`, cut to its width.
fn write_first_line(canvas: &mut Canvas<Paint>, label: &Label, rect: Rect, paint: Paint) {
    if let Some(line) = label.first_line() {
        line.write(canvas, Point::new(rect.x, rect.y), rect.width, paint);
    }
}

/// The label of `edge`, which ends with how many edges its line stands for, that count in the colour of the line.
fn write_counted(canvas: &mut Canvas<Paint>, edge: &Edge, label: &Label, rect: Rect) {
    let count = repeat::count_of(edge);
    let room = rect.width.saturating_sub(cell(text_width(&count)));
    let text = label.without_end(count.len());
    let last = text.height().saturating_sub(1);
    for (row, line) in (0..).zip(text.styled_lines()) {
        let width = if row == last { room } else { rect.width };
        line.write(canvas, Point::new(rect.x, rect.y + row), width, edge.style.text());
    }
    let shown = text.lines.last().map_or(0, |line| cell(text_width(line))).min(room);
    let after = Point::new(rect.x + shown, rect.y + last);
    canvas.text(after, &count, edge.style.lines(Role::Edge));
    let sign = after.x + cell(text_width(&count) - text_width(count.trim_start()));
    canvas.symbol(Point::new(sign, after.y), Symbol::Times, edge.style.lines(Role::Edge));
}

/// The cells off the nodes' borders that edges of different styles both pass through.
fn shared_cells(edges: &[Edge], routes: &[Route]) -> HashSet<Point> {
    let mut first: HashMap<Point, Style> = HashMap::new();
    let mut shared = HashSet::new();
    for (edge, route) in edges.iter().zip(routes) {
        for &cell in route.cells.get(1..).unwrap_or_default() {
            if *first.entry(cell).or_insert(edge.style) != edge.style {
                shared.insert(cell);
            }
        }
    }
    shared
}

/// The line, then its heads: a `shared` cell takes none of the edge's colours, and a line meets a node's border only
/// where it draws no head there.
fn draw_edge(canvas: &mut Canvas<Paint>, edge: &Edge, route: &Route, shared: &HashSet<Point>) {
    let style = edge.style;
    let mut points = route.corners();
    if edge.end == Head::None {
        points.push(route.end);
    }
    if let (Head::Tips(_), Some(&first_out)) = (edge.start, route.cells.get(1)) {
        points[0] = first_out;
    }
    canvas.path(&points, style.line_or(edge.kind), Role::Edge.into()).unwrap_or_default();
    let outside = route.cells.get(1..).unwrap_or_default();
    let styled = outside.windows(2).filter(|pair| !pair.iter().any(|cell| shared.contains(cell)));
    for pair in styled {
        canvas.path(pair, style.line_or(edge.kind), style.lines(Role::Edge)).unwrap_or_default();
    }
    let ends = [(edge.end, route.cells.iter().rev().copied().collect::<Vec<_>>(), route.arrival())];
    let starts = [(edge.start, route.cells.iter().skip(1).copied().collect::<Vec<_>>(), route.departure().opposite())];
    for (head, cells, heading) in ends.into_iter().chain(starts) {
        for (&tip, &cell) in head.tips().iter().zip(&cells) {
            canvas.tip(cell, heading, tip, style.lines(Role::Edge));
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

/// `parts` moved so that `bounds` starts at the top-left corner, `top` rows down.
fn moved(parts: Parts, bounds: Rect, top: u16) -> Parts {
    let point = |point: Point| Point::new(point.x - bounds.x, point.y - bounds.y + top);
    let rect = |rect: Rect| Rect::new(rect.x - bounds.x, rect.y - bounds.y + top, rect.width, rect.height);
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_url_the_canvas_finds_too_long_is_refused_with_its_length() {
        let mut canvas = Canvas::new(1, 1).unwrap();
        let url = "a".repeat(vt_canvas::MAX_URL_LENGTH + 1);

        assert_eq!(link_url(&mut canvas, Rect::new(0, 0, 1, 1), &url), Err(Error::UrlTooLong { bytes: url.len() }));
    }

    #[test]
    fn a_url_past_the_most_a_canvas_holds_is_left_unlinked() {
        let mut canvas = Canvas::new(1, 1).unwrap();
        let cell = Rect::new(0, 0, 1, 1);
        for index in 0..vt_canvas::MAX_URLS {
            link_url(&mut canvas, cell, &index.to_string()).unwrap();
        }

        assert_eq!(link_url(&mut canvas, cell, "one more"), Ok(()));
        assert_eq!(
            canvas.rows(vt_canvas::GlyphSet::Unicode).flatten().find_map(|run| run.url).as_deref(),
            Some((vt_canvas::MAX_URLS - 1).to_string().as_str())
        );
    }
}
