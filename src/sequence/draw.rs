//! Draws a placement on a canvas: the areas filled, lifelines, boxes of participants, block frames, heads, notes, then
//! messages.
//!
//! A message, a frame's border or a note passes in front of a lifeline: the lifeline stops there instead of crossing.
//! What stands on a filled area takes no colour of its own, so that the caller picks one that reads on the fill; heads
//! and notes are not filled, as mermaid fills them with its theme's colours.

use vt_canvas::{Canvas, Corner, Direction, LineKind, Point, Rect, Shape};

use super::backdrop::{Backdrop, Filled};
use super::diagram::Figure;
use super::layout::{Area, Cell, Frame as Block, Head, Layout, Lifeline, Message};
use super::parse::Tip;
use crate::error::{Error, MAX_CELLS};
use crate::label::Label;
use crate::settings::Settings;
use crate::style::Style;
use crate::title::Titled;
use crate::{Paint, Role};

/// The stick figure of an `actor`, over its name.
const PERSON: [&str; 3] = [" o ", "/|\\", "/ \\"];

/// Draws `layout` under `title`, refused when wider than `settings` allow.
pub(super) fn draw(layout: &Layout, title: Option<&str>, settings: Settings) -> Result<Canvas<Paint>, Error> {
    let max_width = settings.max_width;
    let bounds = bounds(layout);
    let (width, height) = (bounds.right - bounds.left + 1, bounds.bottom - bounds.top + 1);
    if width > i32::from(max_width) {
        return Err(Error::TooWide { width: usize::try_from(width).unwrap_or(usize::MAX), max_width: usize::from(max_width) });
    }
    let too_large = || Error::TooLarge {
        width: usize::try_from(width).unwrap_or(usize::MAX),
        height: usize::try_from(height).unwrap_or(usize::MAX),
        max_cells: MAX_CELLS,
    };
    let size = |value: i32| u16::try_from(value).map_err(|_overflow| too_large());
    let Titled { canvas, top } = Titled::new(title, size(width)?, size(height)?, settings)?;
    let mut pen = Pen::on(canvas, (bounds.left, bounds.top - i32::from(top)), layout);
    for lifeline in &layout.lifelines {
        pen.lifeline(lifeline);
    }
    for (x, y) in crossings(layout) {
        pen.text(x, y, " ", pen.over_backdrop((x, y), Role::Plain.into()));
    }
    for group in &layout.groups {
        pen.frame(group.area, LineKind::Light, Corner::Rounded, group.title.as_deref(), group.style);
    }
    for block in &layout.frames {
        pen.block(block);
    }
    for head in &layout.heads {
        pen.head(head);
    }
    for note in &layout.notes {
        pen.frame(note.area, LineKind::Light, Corner::Rounded, None, Style::default());
        pen.centred(&note.label, note.area.left + 2, note.area.top + 1, note.area.right - note.area.left - 3, Role::Label.into());
    }
    for message in &layout.messages {
        pen.message(message);
    }
    for cross in &layout.crosses {
        let paint = pen.over_backdrop((cross.x, cross.y), Role::Edge.into());
        pen.canvas.tip(pen.point(cross.x, cross.y), Direction::Right, vt_canvas::Tip::Cross, paint);
    }
    Ok(pen.canvas)
}

/// The canvas, where the placement's origin falls on it, and what fills it behind the drawing.
#[derive(Debug)]
struct Pen {
    canvas: Canvas<Paint>,
    origin: (i32, i32),
    backdrop: Backdrop,
}

impl Pen {
    /// A pen on an empty `canvas`, whose filled areas it paints.
    fn on(canvas: Canvas<Paint>, origin: (i32, i32), layout: &Layout) -> Self {
        let mut pen = Self { backdrop: Backdrop::default(), canvas, origin };
        let areas = layout.groups.iter().map(|group| (group.area, group.style));
        let outermost_first = areas.chain(layout.frames.iter().rev().map(|frame| (frame.area, frame.style)));
        let filled: Vec<Filled> =
            outermost_first.filter_map(|(area, style)| Some(Filled { border: pen.rect(area), fill: style.fill? })).collect();
        let cards = layout.heads.iter().map(|head| head.area).chain(layout.notes.iter().map(|note| note.area));
        let cards: Vec<Rect> = cards.map(|area| pen.rect(area)).collect();
        pen.backdrop = Backdrop::new(pen.canvas.width(), pen.canvas.height(), &filled, &cards);
        pen.backdrop.paint(&mut pen.canvas);
        pen
    }

    /// `paint` on what fills the area at column `x`, row `y`.
    fn over_backdrop(&self, (x, y): (i32, i32), paint: Paint) -> Paint {
        Paint { fill: self.backdrop.at(self.point(x, y)), ..paint }
    }

    fn point(&self, x: i32, y: i32) -> Point {
        let cell = |value: i32| u16::try_from(value).unwrap_or(u16::MAX);
        Point::new(cell(x - self.origin.0), cell(y - self.origin.1))
    }

    fn rect(&self, area: Area) -> Rect {
        let at = self.point(area.left, area.top);
        let size = |value: i32| u16::try_from(value).unwrap_or(0);
        Rect::new(at.x, at.y, size(area.right - area.left + 1), size(area.bottom - area.top + 1))
    }

    fn text(&mut self, x: i32, y: i32, text: &str, paint: Paint) {
        let at = self.point(x, y);
        self.canvas.text(at, text, paint);
    }

    fn horizontal(&mut self, y: i32, from_x: i32, to_x: i32, kind: LineKind, paint: Paint) {
        let (from, to) = (self.point(from_x, y), self.point(to_x, y));
        self.canvas.horizontal(from.y, from.x, to.x, kind, paint);
    }

    fn vertical(&mut self, x: i32, from_y: i32, to_y: i32, kind: LineKind, paint: Paint) {
        let (from, to) = (self.point(x, from_y), self.point(x, to_y));
        self.canvas.vertical(from.x, from.y, to.y, kind, paint);
    }

    /// The same down a column that areas of different fills cross: each run of rows reaches the first row of the next,
    /// which draws over it, so the line has no gap.
    fn vertical_over_backdrop(&mut self, x: i32, from_y: i32, to_y: i32, kind: LineKind) {
        let mut y = from_y;
        while y < to_y {
            let paint = self.over_backdrop((x, y), Role::Edge.into());
            let next = (y + 1..to_y).find(|&row| self.over_backdrop((x, row), Role::Edge.into()) != paint).unwrap_or(to_y);
            self.vertical(x, y, next, kind, paint);
            y = next;
        }
    }

    /// A frame in the border colour of `style`, with its title in the top border after `┌─ `, cut with an ellipsis to
    /// leave ` ─┐`.
    fn frame(&mut self, area: Area, kind: LineKind, corner: Corner, title: Option<&str>, style: Style) {
        let rect = self.rect(area);
        let corner_at = (area.left, area.top);
        self.canvas.frame(rect, kind, corner, self.over_backdrop(corner_at, style.lines(Role::Group)));
        if let Some(title) = title {
            self.title(area, area.top, title, self.over_backdrop(corner_at, Role::Group.into()));
        }
    }

    /// A block's frame, square, dashed for a `rect`, and its dividers, dashed lines with their titles.
    fn block(&mut self, block: &Block) {
        let kind = if block.dashed { LineKind::Dashed } else { LineKind::Light };
        self.frame(block.area, kind, Corner::Square, Some(block.title.as_str()), block.style);
        let paint = self.over_backdrop((block.area.left, block.area.top), Role::Group.into());
        for divider in &block.dividers {
            self.horizontal(divider.row, block.area.left, block.area.right, LineKind::Dashed, paint);
            self.title(block.area, divider.row, &divider.title, paint);
        }
    }

    /// `title` on row `y` of a frame, between ` ` after its second column and ` ` before its last two, cut to fit.
    fn title(&mut self, area: Area, y: i32, title: &str, paint: Paint) {
        let room = area.right - area.left - 5;
        if title.is_empty() || room <= 0 {
            return;
        }
        let written = i32::try_from(vt_canvas::text_width(title)).unwrap_or(i32::MAX).min(room);
        let at = self.point(area.left + 3, y);
        self.canvas.text_cut(at, title, u16::try_from(room).unwrap_or(0), paint);
        self.text(area.left + 2, y, " ", paint);
        self.text(area.left + 3 + written, y, " ", paint);
    }

    /// Each line of `label` centred in `width` columns from `left`, cut with an ellipsis to the label's width.
    fn centred(&mut self, label: &Label, left: i32, top: i32, width: i32, paint: Paint) {
        for (row, line) in (top..).zip(label.styled_lines()) {
            let line_width = i32::try_from(vt_canvas::text_width(line.text)).unwrap_or(i32::MAX).min(i32::from(label.width));
            let at = self.point(left + (width - line_width).max(0) / 2, row);
            line.write(&mut self.canvas, at, label.width, paint);
        }
    }

    /// Each line of `label` from `at`, cut with an ellipsis to the label's width.
    fn left_aligned(&mut self, label: &Label, at: Cell, paint: Paint) {
        for (row, line) in (at.y..).zip(label.styled_lines()) {
            let start = self.point(at.x, row);
            line.write(&mut self.canvas, start, label.width, paint);
        }
    }

    /// Light, heavy where the participant is active; an activation of one row still shows on two.
    fn lifeline(&mut self, lifeline: &Lifeline) {
        if lifeline.bottom <= lifeline.top {
            return;
        }
        self.vertical_over_backdrop(lifeline.x, lifeline.top, lifeline.bottom, LineKind::Light);
        for span in lifeline.active.iter().filter(|span| span.top < lifeline.bottom) {
            let (start, end) = (span.top.max(lifeline.top), span.bottom.max(span.top + 1).min(lifeline.bottom));
            self.vertical_over_backdrop(lifeline.x, start, end, LineKind::Heavy);
        }
    }

    fn head(&mut self, head: &Head) {
        let area = head.area;
        let width = area.right - area.left + 1;
        match head.figure {
            Figure::Box => {
                let rect = self.rect(area);
                self.canvas.frame(rect, LineKind::Light, Corner::Square, Role::Node.into());
                self.centred(&head.label, area.left + 1, area.top + 1, width - 2, Role::Label.into());
            }
            Figure::Database => {
                let rect = self.rect(area);
                self.canvas.shape(rect, Shape::Cylinder, Role::Node.into());
                self.centred(&head.label, area.left + 1, area.top + 2, width - 2, Role::Label.into());
            }
            Figure::Person => {
                let middle = area.left + (width - 1) / 2;
                for (row, line) in (area.top..).zip(PERSON) {
                    self.text(middle - 1, row, line, Role::Node.into());
                }
                self.centred(&head.label, area.left, area.top + 3, width, Role::Label.into());
            }
        }
    }

    /// The line, its tips and its label, on what fills the area holding it.
    fn message(&mut self, message: &Message) {
        let [line, text] = [Role::Edge, Role::Label].map(|role| self.over_backdrop((message.start, message.row), role.into()));
        let kind = if message.dotted { LineKind::Dashed } else { LineKind::Light };
        let (start, end, row) = (message.start, message.end, message.row);
        if message.to_itself {
            let points = [self.point(start, row), self.point(end, row), self.point(end, row + 1), self.point(start, row + 1)];
            self.canvas.path(&points, kind, line).unwrap_or_default();
            self.tip(message.tip, (start, row + 1), Direction::Left, line);
            self.tip(message.back_tip, (start, row), Direction::Left, line);
            self.left_aligned(&message.label, message.label_at, text);
            return;
        }
        let (forward, back) = if end >= start { (Direction::Right, Direction::Left) } else { (Direction::Left, Direction::Right) };
        self.horizontal(row, start, end, kind, line);
        self.tip(message.tip, (end, row), forward, line);
        self.tip(message.back_tip, (start, row), back, line);
        self.centred(&message.label, message.label_at.x, message.label_at.y, i32::from(message.label.width), text);
    }

    fn tip(&mut self, tip: Tip, (x, y): (i32, i32), direction: Direction, paint: Paint) {
        let drawn = match tip {
            Tip::None => return,
            Tip::Arrow => vt_canvas::Tip::Arrow,
            Tip::Cross => vt_canvas::Tip::Cross,
        };
        let at = self.point(x, y);
        self.canvas.tip(at, direction, drawn, paint);
    }
}

/// The smallest area holding every part.
fn bounds(layout: &Layout) -> Area {
    let heads = layout.heads.iter().map(|head| head.area);
    let notes = layout.notes.iter().map(|note| note.area);
    let frames = layout.frames.iter().map(|frame| frame.area);
    let groups = layout.groups.iter().map(|group| group.area);
    let lifelines =
        layout.lifelines.iter().map(|lifeline| Area { left: lifeline.x, top: lifeline.top, right: lifeline.x, bottom: lifeline.bottom });
    let messages = layout.messages.iter().map(|message| {
        let label_right = message.label_at.x + i32::from(message.label.width) - 1;
        let row = message.row + i32::from(message.to_itself);
        Area {
            left: message.start.min(message.end).min(message.label_at.x),
            top: message.label_at.y.min(message.row),
            right: message.start.max(message.end).max(label_right),
            bottom: row,
        }
    });
    let all = heads.chain(notes).chain(frames).chain(groups).chain(lifelines).chain(messages);
    all.reduce(Area::union).unwrap_or(Area { left: 0, top: 0, right: 0, bottom: 0 })
}

/// The cells of the lifelines a message, a frame's border, a divider or a note passes in front of.
fn crossings(layout: &Layout) -> Vec<(i32, i32)> {
    let mut rows: Vec<(i32, i32, i32)> = Vec::new();
    for message in &layout.messages {
        let (left, right) = (message.start.min(message.end), message.start.max(message.end));
        rows.push((left, right, message.row));
        if message.to_itself {
            rows.push((left, right, message.row + 1));
        }
    }
    for frame in &layout.frames {
        let area = frame.area;
        let borders = [area.top, area.bottom].into_iter().chain(frame.dividers.iter().map(|divider| divider.row));
        rows.extend(borders.map(|y| (area.left + 1, area.right - 1, y)));
    }
    for note in &layout.notes {
        rows.extend((note.area.top..=note.area.bottom).map(|y| (note.area.left, note.area.right, y)));
    }
    for group in &layout.groups {
        rows.extend([group.area.top, group.area.bottom].map(|y| (group.area.left + 1, group.area.right - 1, y)));
    }
    layout
        .lifelines
        .iter()
        .flat_map(|lifeline| {
            rows.iter()
                .filter(move |&&(left, right, y)| (left..=right).contains(&lifeline.x) && (lifeline.top..=lifeline.bottom).contains(&y))
                .map(move |&(_, _, y)| (lifeline.x, y))
        })
        .collect()
}
