//! Where each part of a gantt chart goes: the names in a gutter left of their bars, or each on a row of its own over
//! its bar, then the axis, its labels and the `vert` markers' names under the bars.

use std::ops::Range;

use vt_canvas::{LineKind, Point};

use super::axis::{self, Scale};
use super::diagram::{Diagram, Row, Task};
use crate::Role;
use crate::error::Error;
use crate::label::Label;

/// Narrowest room the bars may take.
const MIN_BARS: u16 = 10;
/// Columns a task stands in from its section's title.
const INDENT: u16 = 2;

/// Where the names go.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Form {
    /// In a gutter left of the bars as wide as the widest name, cut to half the width or to `cut` columns, whichever is more.
    Gutter { cut: u16 },
    /// Each on a row of its own, over its bar.
    Stacked,
}

/// What a placement draws, each part where it goes.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(super) struct Layout {
    pub(super) width: u16,
    pub(super) height: u16,
    pub(super) lines: Vec<Line>,
    pub(super) bars: Vec<Bar>,
    pub(super) texts: Vec<Text>,
}

/// A straight line from `from` to `to`, on one row or one column.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct Line {
    pub(super) from: Point,
    pub(super) to: Point,
    pub(super) kind: LineKind,
}

impl Line {
    /// Down column `x` from row `top` to row `bottom`.
    fn down(x: u16, top: u16, bottom: u16, kind: LineKind) -> Self {
        Self { from: Point::new(x, top), to: Point::new(x, bottom), kind }
    }
}

/// A task's figure on row `y`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Bar {
    pub(super) y: u16,
    pub(super) figure: Figure,
    pub(super) role: Role,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum Figure {
    /// A bar over these eighths of a column from the left.
    Span(Range<u32>),
    /// A diamond in this column.
    Milestone(u16),
}

/// A label's lines from `at` down, each cut to `width`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Text {
    pub(super) label: Label,
    pub(super) at: Point,
    pub(super) width: u16,
    pub(super) role: Role,
}

/// The rows of `diagram` in `form`, the bars taking every column the names leave of `max_width`; too wide when they
/// leave fewer than [`MIN_BARS`].
pub(super) fn place(diagram: &Diagram, form: Form, max_width: u16) -> Result<Layout, Error> {
    let Some(span) = diagram.span else { return Ok(Layout::default()) };
    let gutter = match form {
        Form::Gutter { cut } => Some(gutter(diagram, cut, max_width)),
        Form::Stacked => None,
    };
    let x = gutter.map_or(0, |gutter| gutter + 1);
    if max_width < x + MIN_BARS {
        return Err(Error::TooWide { width: usize::from(x + MIN_BARS), max_width: usize::from(max_width) });
    }
    let rows = Rows { scale: Scale { span, x, columns: max_width - x }, gutter, width: max_width };
    let placed = rows.placed(diagram);
    let axis = rows.axis(diagram, placed.height);
    Ok(Layout { width: max_width, ..placed.with(axis) })
}

impl Layout {
    /// Both drawings in one.
    fn with(self, other: Self) -> Self {
        Self {
            width: self.width,
            height: self.height.max(other.height),
            lines: [self.lines, other.lines].concat(),
            bars: [self.bars, other.bars].concat(),
            texts: [self.texts, other.texts].concat(),
        }
    }
}

/// Columns the names take in a gutter: the widest name's, cut to half of `max_width` or to `cut`, whichever is more.
fn gutter(diagram: &Diagram, cut: u16, max_width: u16) -> u16 {
    widest_name(diagram).min(cut.max(max_width.saturating_sub(1) / 2))
}

/// Columns the widest section title or task name takes, a task's indent included.
fn widest_name(diagram: &Diagram) -> u16 {
    let width = |row: &Row| match row {
        Row::Section(title) => title.width,
        Row::Task(task) => indent(task) + task.name.width,
    };
    diagram.rows.iter().map(width).max().unwrap_or(0)
}

fn indent(task: &Task) -> u16 {
    if task.in_section { INDENT } else { 0 }
}

/// How the rows are placed: names in a `gutter` when there is one, else over their bars, and bars on `scale`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Rows {
    scale: Scale,
    gutter: Option<u16>,
    width: u16,
}

impl Rows {
    /// Each section's title, then each task's name and bar, a row each or two when stacked.
    fn placed(self, diagram: &Diagram) -> Layout {
        let mut layout = Layout::default();
        let mut y = 0;
        for row in &diagram.rows {
            match row {
                Row::Section(title) => {
                    layout.texts.push(Text { label: title.clone(), at: Point::new(0, y), width: self.names(), role: Role::Group });
                    y += title.height().saturating_sub(1);
                }
                Row::Task(task) => {
                    let x = if self.stacked() { 0 } else { indent(task) };
                    layout.texts.push(Text {
                        label: task.name.clone(),
                        at: Point::new(x, y),
                        width: self.names().saturating_sub(x),
                        role: Role::Label,
                    });
                    if self.stacked() {
                        y += 1;
                    }
                    layout.bars.push(self.bar(task, y));
                }
            }
            y += 1;
        }
        Layout { height: y, ..layout }
    }

    /// Whether each name is on a row of its own over its bar.
    fn stacked(self) -> bool {
        self.gutter.is_none()
    }

    /// Columns a name may take.
    fn names(self) -> u16 {
        self.gutter.unwrap_or(self.width)
    }

    fn bar(self, task: &Task, y: u16) -> Bar {
        let eighths = self.scale.fill(task.start, task.end);
        let figure = if task.milestone {
            Figure::Milestone(self.scale.column_of_eighth(eighths.start.midpoint(eighths.end)))
        } else {
            Figure::Span(eighths)
        };
        Bar { y, figure, role: task.role }
    }

    /// Each `vert` marker's line through the rows above `row`, the axis on it, its ticks and their labels under it, then
    /// each marker's name on a row of its own.
    fn axis(self, diagram: &Diagram, row: u16) -> Layout {
        let mut layout = Layout::default();
        if let Some(last) = row.checked_sub(1) {
            let lines = diagram.verts.iter().map(|vert| self.scale.column(vert.at)).map(|x| Line::down(x, 0, last, LineKind::Dashed));
            layout.lines.extend(lines);
        }
        layout.lines.push(Line { from: Point::new(self.scale.x, row), to: Point::new(self.width - 1, row), kind: LineKind::Light });
        for tick in axis::ticks(&diagram.axis, self.scale, self.width) {
            layout.lines.push(Line::down(tick.column, row, row + 1, LineKind::Light));
            layout.texts.push(Text { width: tick.label.width, label: tick.label, at: Point::new(tick.x, row + 1), role: Role::Label });
        }
        for (y, vert) in (row + 2..).zip(&diagram.verts) {
            let width = vert.name.width.min(self.width);
            let x = axis::centred_under(self.scale.column(vert.at), width, self.width).unwrap_or(0);
            layout.texts.push(Text { label: vert.name.clone(), at: Point::new(x, y), width, role: Role::Label });
        }
        Layout { height: row + 2 + u16::try_from(diagram.verts.len()).unwrap_or(u16::MAX), ..layout }
    }
}
