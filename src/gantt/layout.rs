//! Where each part of a gantt chart goes: the names in a gutter left of their bars, or each on rows of its own over its
//! bar, then the axis, its labels and the `vert` markers' names under the bars.

use std::ops::Range;

use vt_canvas::{LineKind, Point};

use super::axis::{self, Scale, Tick};
use super::diagram::{Diagram, Row, Task, Vert};
use crate::Role;
use crate::error::Error;
use crate::label::{Label, Wrap};
use crate::markup::Markup;
use crate::settings::Settings;

/// Narrowest room the bars may take.
const MIN_BARS: u16 = 10;
/// Most rows a name may take beside its bar: past it, names go over their bars.
const MOST_NAME_ROWS: u16 = 3;
/// Columns between two `vert` markers' names.
const GAP: u16 = 2;
/// Fewest columns from a date line to the next: closer, they read as a pattern, not as dates.
const MIN_DATE_GAP: u16 = 5;
/// Columns a task stands in from its section's title.
const INDENT: u16 = 2;

/// Where the names go.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Form {
    /// In a gutter left of the bars, wrapped to half the width or to `columns`, whichever is more.
    Gutter { columns: u16 },
    /// Each on rows of its own, over its bar.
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
    pub(super) role: Role,
}

impl Line {
    /// Down column `x` from row `top` to row `bottom`.
    fn down(x: u16, top: u16, bottom: u16, kind: LineKind) -> Self {
        Self { from: Point::new(x, top), to: Point::new(x, bottom), kind, role: Role::Edge }
    }

    /// Along row `y` from column `left` to column `right`.
    fn axis(left: u16, right: u16, y: u16) -> Self {
        Self { from: Point::new(left, y), to: Point::new(right, y), kind: LineKind::Light, role: Role::Edge }
    }

    /// The date line of a tick in column `x`, from the first row to the axis on row `axis`.
    fn date(x: u16, axis: u16) -> Self {
        Self { role: Role::Grid, ..Self::down(x, 0, axis, LineKind::Dotted) }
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

/// The rows of `diagram` in `form`, the bars taking every column the names leave of the width; too wide when they leave
/// fewer than [`MIN_BARS`], or when a name takes more than [`MOST_NAME_ROWS`] beside its bar.
pub(super) fn place(diagram: &Diagram, form: Form, settings: Settings) -> Result<Layout, Error> {
    let Some(span) = diagram.span else { return Ok(Layout::default()) };
    let max_width = settings.max_width;
    let too_wide = |width: u16| Err(Error::TooWide { width: usize::from(width), max_width: usize::from(max_width) });
    let (rows, x) = match form {
        Form::Gutter { columns } => {
            let rows = labelled(diagram, columns.max(max_width.saturating_sub(1) / 2), settings);
            if rows.iter().any(|row| row.name_rows() > MOST_NAME_ROWS) {
                return too_wide(max_width.saturating_add(1));
            }
            let gutter = rows.iter().map(Labelled::gutter).max().unwrap_or(0);
            (rows, gutter + 1)
        }
        Form::Stacked => (labelled(diagram, max_width, settings), 0),
    };
    if max_width < x + MIN_BARS {
        return too_wide(x + MIN_BARS);
    }
    let grid = Grid { scale: Scale { span, x, columns: max_width - x }, form, width: max_width };
    let placed = grid.placed(rows);
    let axis = grid.axis(diagram, placed.height);
    Ok(Layout { width: max_width, ..placed.with(axis) })
}

/// A row's text wrapped to the columns it may take: a section's title, or a task's name with its bar.
#[derive(Debug, Clone, PartialEq, Eq)]
enum Labelled<'a> {
    Section(Label),
    Task { task: &'a Task, name: Label, indent: u16 },
}

/// The rows of `diagram`, each task's name with its indent wrapped to `columns`, in bold when it is critical, and each
/// section's title to the whole width, as no bar stands beside it.
fn labelled(diagram: &Diagram, columns: u16, settings: Settings) -> Vec<Labelled<'_>> {
    let wrap = |columns: u16| Wrap::to(usize::from(columns), settings.long_words).tight();
    diagram
        .rows
        .iter()
        .map(|row| match row {
            Row::Section(title) => Labelled::Section(Label::broken_as_written(title, Markup::None, wrap(settings.max_width))),
            Row::Task(task) => {
                let indent = if task.in_section { INDENT } else { 0 };
                let name = Label::wrapped_as_written(&task.name, wrap(columns.saturating_sub(indent)));
                Labelled::Task { task, name: if task.role == Role::Critical { name.bold() } else { name }, indent }
            }
        })
        .collect()
}

impl Labelled<'_> {
    /// Rows a task's name takes, none for a section's title.
    fn name_rows(&self) -> u16 {
        if let Self::Task { name, .. } = self { name.height() } else { 0 }
    }

    /// Columns a task's name and its indent take left of its bar, none for a section's title.
    fn gutter(&self) -> u16 {
        if let Self::Task { name, indent, .. } = self { indent + name.width } else { 0 }
    }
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

/// The rows' grid: names in `form`, bars on `scale`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Grid {
    scale: Scale,
    form: Form,
    width: u16,
}

impl Grid {
    /// Each section's title, then each task's name, its bar beside its first row or under its last.
    fn placed(self, rows: Vec<Labelled<'_>>) -> Layout {
        let mut layout = Layout::default();
        let mut y = 0;
        for row in rows {
            let text = |label: Label, x: u16, role| Text { width: label.width, label, at: Point::new(x, y), role };
            match row {
                Labelled::Section(title) => {
                    let below = y + title.height();
                    layout.texts.push(text(title, 0, Role::Group));
                    y = below;
                }
                Labelled::Task { task, name, indent } => {
                    let below = y + name.height();
                    let (x, bar, next) = if self.form == Form::Stacked { (0, below, below + 1) } else { (indent, y, below) };
                    layout.texts.push(text(name, x, Role::Label));
                    layout.bars.push(self.bar(task, bar));
                    y = next;
                }
            }
        }
        Layout { height: y, ..layout }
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

    /// The lines through the rows above `row`, the axis on it, its ticks and their labels under it, then the names of the
    /// `vert` markers.
    fn axis(self, diagram: &Diagram, row: u16) -> Layout {
        let ticks = axis::ticks(&diagram.axis, self.scale, self.width);
        let verts: Vec<u16> = diagram.verts.iter().map(|vert| self.scale.column(vert.at)).collect();
        let mut layout = Layout { lines: self.lines(&ticks, &verts, row), ..Layout::default() };
        for tick in ticks {
            layout.texts.push(Text { width: tick.label.width, label: tick.label, at: Point::new(tick.x, row + 1), role: Role::Label });
        }
        layout.texts.extend(self.vert_names(&diagram.verts, row + 2));
        let height = layout.texts.iter().map(|text| text.at.y + 1).fold(row + 2, u16::max);
        Layout { height, ..layout }
    }

    /// The date lines, then those of the `vert` markers, then the axis on `row`, over them so it stays whole, then its
    /// ticks: each the foot of its date line, or down to its label where there is none.
    fn lines(self, ticks: &[Tick], verts: &[u16], row: u16) -> Vec<Line> {
        let axis = Line::axis(self.scale.x, self.width - 1, row);
        if !self.has_date_lines(ticks, row) {
            let marks = ticks.iter().map(|tick| Line::down(tick.column, row, row + 1, LineKind::Light));
            let markers = verts.iter().filter(|_| row > 0).map(|&x| Line::down(x, 0, row - 1, LineKind::Dashed));
            return markers.chain([axis]).chain(marks).collect();
        }
        let ticked = |x: u16| ticks.iter().any(|tick| tick.column == x);
        let dates = ticks.iter().map(|tick| tick.column).filter(|x| !verts.contains(x)).map(|x| Line::date(x, row));
        let markers = verts.iter().map(|&x| Line::down(x, 0, if ticked(x) { row } else { row - 1 }, LineKind::Dashed));
        dates.chain(markers).chain([axis]).collect()
    }

    /// Whether date lines help more than they clutter: not among names over their bars, where they are cut on every
    /// other row, nor closer than [`MIN_DATE_GAP`].
    fn has_date_lines(self, ticks: &[Tick], row: u16) -> bool {
        let far = |pair: &[Tick]| pair[1].column - pair[0].column >= MIN_DATE_GAP;
        row > 0 && self.form != Form::Stacked && ticks.windows(2).all(far)
    }

    /// Each marker's name under its line, from the left, on the first row from `top` down with room for it.
    fn vert_names(self, verts: &[Vert], top: u16) -> Vec<Text> {
        let mut texts: Vec<Text> = verts
            .iter()
            .map(|vert| {
                let width = vert.name.width.min(self.width);
                let x = axis::centred_under(self.scale.column(vert.at), width, self.width).unwrap_or(0);
                Text { label: vert.name.clone(), at: Point::new(x, top), width, role: Role::Label }
            })
            .collect();
        texts.sort_by_key(|text| text.at.x);
        let mut free_from: Vec<u16> = Vec::new();
        for text in &mut texts {
            let row = free_from.iter().position(|&free| free <= text.at.x).unwrap_or(free_from.len());
            let after = text.at.x + text.width + GAP;
            match free_from.get_mut(row) {
                Some(free) => *free = after,
                None => free_from.push(after),
            }
            text.at.y += u16::try_from(row).unwrap_or(u16::MAX);
        }
        texts
    }
}
