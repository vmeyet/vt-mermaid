//! Where each part of a journey goes: a table of names, scores and actors under one row of column heads, or each task's
//! name on rows of its own over its score and actors.

use vt_canvas::{Point, text_width};

use super::diagram::{Diagram, Score, Task};
use super::marks::Marks;
use crate::Role;
use crate::cell::cell;
use crate::error::Error;
use crate::label::{Label, Wrap};
use crate::markup::Markup;
use crate::settings::Settings;

/// Widest line of a text, however wide the drawing may be: a longer one is hard to read.
const MAX_COLUMNS: u16 = 80;
/// Widest line of a score's text: a number is a few digits, and any other text wraps.
const SCORE_COLUMNS: u16 = 10;
/// Narrowest column the names or the actors wrap to beside each other.
const MIN_COLUMN: u16 = 16;
/// Columns between two columns.
const GAP: u16 = 2;
/// Columns between a score's marks and its text.
const SCORE_GAP: u16 = 1;
/// Columns a task stands in from its section's name, a name's further lines from its first in a table, and a score from
/// the name over it.
const INDENT: u16 = 2;
/// Rows between two sections.
const SECTION_GAP: u16 = 1;
/// The heads of the columns the scores and the actors stand in.
const SCORE_HEAD: &str = "Score";
const ACTORS_HEAD: &str = "Actors";

/// How a journey is placed: its form, and the columns of the longest word kept whole where a line is narrower.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct Fit {
    form: Form,
    word: usize,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Form {
    /// Names, scores and actors side by side.
    Table,
    /// Each name on rows of its own, over its score and its actors.
    Stacked,
}

impl Fit {
    /// Every fit, the easiest to read first.
    pub(super) const ALL: [Self; 3] =
        [Self { form: Form::Table, word: 30 }, Self { form: Form::Stacked, word: 30 }, Self { form: Form::Stacked, word: 10 }];
}

/// What a placement draws, each part where it goes.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(super) struct Layout {
    pub(super) width: u16,
    pub(super) height: u16,
    pub(super) texts: Vec<Text>,
    pub(super) scales: Vec<Scale>,
}

/// A label's lines from `at` down, those after the first `hang` columns further right.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Text {
    pub(super) label: Label,
    pub(super) at: Point,
    pub(super) hang: u16,
    pub(super) role: Role,
}

/// A score's marks from `at` on, a column each.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct Scale {
    pub(super) at: Point,
    pub(super) marks: Marks,
}

impl Text {
    fn new(label: Label, at: Point, role: Role) -> Self {
        Self { label, at, hang: 0, role }
    }

    fn right(&self) -> u16 {
        self.at.x.saturating_add(hanging_width(&self.label, self.hang))
    }
}

impl Layout {
    /// `diagram` placed as `fit` says; too wide when a column has less room than it may take, or than its longest word kept
    /// whole.
    pub(super) fn new(diagram: &Diagram, fit: Fit, settings: Settings) -> Result<Self, Error> {
        let texts = Texts { word: fit.word, settings };
        let columns = match fit.form {
            Form::Table => Columns::side_by_side(diagram, texts)?,
            Form::Stacked => Columns::stacked(diagram, texts),
        };
        columns.placed(diagram).within(settings.max_width)
    }

    /// The same as wide as its parts, refused over `max_width`.
    fn within(self, max_width: u16) -> Result<Self, Error> {
        let scales = self.scales.iter().map(|scale| scale.at.x.saturating_add(scale.marks.width()));
        let width = self.texts.iter().map(Text::right).chain(scales).max().unwrap_or(0);
        if width > max_width { Err(too_wide(width, max_width)) } else { Ok(Self { width, ..self }) }
    }
}

fn too_wide(width: u16, max_width: u16) -> Error {
    Error::TooWide { width: usize::from(width), max_width: usize::from(max_width) }
}

/// How texts wrap: at spaces, a word up to `word` columns kept whole.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Texts {
    word: usize,
    settings: Settings,
}

impl Texts {
    fn wrap(self, columns: u16) -> Wrap {
        let columns = usize::from(columns.min(MAX_COLUMNS));
        Wrap { columns, word: columns.max(self.word), long_words: self.settings.long_words }
    }

    fn wrapped(self, text: &str, columns: u16) -> Label {
        Label::broken_as_written(text, Markup::None, self.wrap(columns))
    }

    /// A task's name in a table, its further lines standing in so that none reads as another task.
    fn hanging_name(self, task: &Task, columns: u16) -> Name {
        let label = self.wrapped(&task.name, columns);
        if label.height() < 2 {
            return Name { label, hang: 0 };
        }
        Name { label: self.wrapped(&task.name, columns.saturating_sub(INDENT)), hang: INDENT }
    }

    fn score(self, score: &Score) -> PlacedScore {
        let text = score.text.as_deref().map(|text| self.wrapped(text, SCORE_COLUMNS)).unwrap_or_default();
        PlacedScore { marks: score.marks, text }
    }

    /// A task's actors in the order written, a line ending between two of them where it can.
    fn actors(self, task: &Task, columns: u16) -> Label {
        Label::listed(&task.actors, self.wrap(columns))
    }
}

/// A task's name wrapped, its lines after the first `hang` columns in.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Name {
    label: Label,
    hang: u16,
}

impl Name {
    fn width(&self) -> u16 {
        hanging_width(&self.label, self.hang)
    }
}

/// A score's marks, then its text wrapped.
#[derive(Debug, Clone, PartialEq, Eq)]
struct PlacedScore {
    marks: Option<Marks>,
    text: Label,
}

impl PlacedScore {
    /// Columns from the score's first to its text.
    fn text_x(&self) -> u16 {
        self.marks.map_or(0, |marks| marks.width() + SCORE_GAP)
    }

    fn width(&self) -> u16 {
        let marks = self.marks.map_or(0, Marks::width);
        if self.text.width > 0 { self.text_x() + self.text.width } else { marks }
    }

    fn height(&self) -> u16 {
        self.text.height().max(u16::from(self.marks.is_some()))
    }
}

/// Where each column starts, and how wide the texts in it may be.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Columns {
    texts: Texts,
    form: Form,
    indent: u16,
    names: u16,
    score_x: u16,
    actors_x: u16,
}

impl Columns {
    /// Names, scores and actors side by side: each as wide as its widest text when they fit, else the names and the actors
    /// share what the scores leave, half of it at least for one that needs more; too wide when it is under
    /// [`MIN_COLUMN`].
    fn side_by_side(diagram: &Diagram, texts: Texts) -> Result<Self, Error> {
        let max_width = texts.settings.max_width;
        let indent = indent(diagram);
        let scores = scores_width(diagram, texts).max(head_width(SCORE_HEAD));
        let (names, actors) = (names_width(diagram, texts, MAX_COLUMNS), actors_width(diagram, texts));
        let taken = indent + GAP + scores + if actors > 0 { GAP } else { 0 };
        let room = max_width.saturating_sub(taken);
        let share = |own: u16, other: u16| own.min(room.saturating_sub(other).max(room / 2));
        let (least_names, least_actors) = (names.min(MIN_COLUMN), actors.min(MIN_COLUMN));
        if share(names, actors) < least_names || share(actors, names) < least_actors {
            return Err(too_wide(taken + least_names + least_actors, max_width));
        }
        let names = share(names, actors);
        let score_x = indent + names_width(diagram, texts, names) + GAP;
        Ok(Self { texts, form: Form::Table, indent, names, score_x, actors_x: score_x + scores + GAP })
    }

    /// Names over the whole width, their scores and actors under them.
    fn stacked(diagram: &Diagram, texts: Texts) -> Self {
        let indent = indent(diagram);
        let score_x = indent + INDENT;
        Self {
            texts,
            form: Form::Stacked,
            indent,
            names: texts.settings.max_width.saturating_sub(indent),
            score_x,
            actors_x: score_x + scores_width(diagram, texts) + GAP,
        }
    }

    /// Each section's name over its tasks, the column heads on the first row of a table.
    fn placed(self, diagram: &Diagram) -> Layout {
        let headed = self.form == Form::Table && tasks(diagram).next().is_some();
        let mut layout = if headed { self.heads(diagram) } else { Layout::default() };
        let mut y: u16 = 0;
        for (index, section) in diagram.sections.iter().enumerate() {
            let first_row = headed && index == 0;
            if let Some(name) = &section.name {
                let columns = if first_row { self.indent + self.names } else { self.texts.settings.max_width };
                let label = self.texts.wrapped(name, columns);
                let below = y.saturating_add(label.height());
                layout.texts.push(Text::new(label, Point::new(0, y), section.role));
                y = below;
            } else {
                y = y.saturating_add(u16::from(first_row));
            }
            for task in &section.tasks {
                let placed = self.task(task, y);
                y = placed.height;
                layout.texts.extend(placed.texts);
                layout.scales.extend(placed.scales);
            }
            layout.height = y;
            y = y.saturating_add(SECTION_GAP);
        }
        layout
    }

    fn heads(self, diagram: &Diagram) -> Layout {
        let head = |text: &str, x: u16| Text::new(Label::whole_line(text), Point::new(x, 0), Role::Label);
        let actors = tasks(diagram).any(|task| !task.actors.is_empty()).then(|| head(ACTORS_HEAD, self.actors_x));
        Layout { texts: std::iter::once(head(SCORE_HEAD, self.score_x)).chain(actors).collect(), ..Layout::default() }
    }

    /// `task` from row `top` down to the layout's height, its score and actors beside its name's first row or under its
    /// last.
    fn task(self, task: &Task, top: u16) -> Layout {
        let Name { label, hang } = match self.form {
            Form::Table => self.texts.hanging_name(task, self.names),
            Form::Stacked => Name { label: self.texts.wrapped(&task.name, self.names), hang: 0 },
        };
        let under_name = top.saturating_add(label.height());
        let row = if self.form == Form::Stacked { under_name } else { top };
        let score = self.texts.score(&task.score);
        let actors = self.texts.actors(task, self.texts.settings.max_width.saturating_sub(self.actors_x));
        let height = under_name.max(row.saturating_add(score.height().max(actors.height())));
        let score_text_x = self.score_x + score.text_x();
        let score_at = Point::new(self.score_x, row);
        let scales = score.marks.map(|marks| Scale { at: score_at, marks }).into_iter().collect();
        let texts = vec![
            Text { hang, ..Text::new(label, Point::new(self.indent, top), Role::Label) },
            Text::new(score.text, Point::new(score_text_x, row), Role::Label),
            Text::new(actors, Point::new(self.actors_x, row), Role::Label),
        ];
        Layout { height, texts, scales, ..Layout::default() }
    }
}

fn tasks(diagram: &Diagram) -> impl Iterator<Item = &Task> {
    diagram.sections.iter().flat_map(|section| &section.tasks)
}

/// Columns the tasks stand in, none in a journey without a section's name.
fn indent(diagram: &Diagram) -> u16 {
    if diagram.sections.iter().any(|section| section.name.is_some()) { INDENT } else { 0 }
}

/// Columns of the widest name wrapped to `columns`, past the indent of the tasks; the first section's name counts, as the
/// column heads stand beside it.
fn names_width(diagram: &Diagram, texts: Texts, columns: u16) -> u16 {
    let indent = indent(diagram);
    let section = diagram.sections.first().and_then(|section| section.name.as_ref());
    let section = section.map_or(0, |name| texts.wrapped(name, columns.saturating_add(indent)).width.saturating_sub(indent));
    tasks(diagram).map(|task| texts.hanging_name(task, columns).width()).fold(section, u16::max)
}

/// Columns of the widest score, its marks and its text.
fn scores_width(diagram: &Diagram, texts: Texts) -> u16 {
    tasks(diagram).map(|task| texts.score(&task.score).width()).max().unwrap_or(0)
}

/// Columns of the widest actors and of their head, none in a journey without actors.
fn actors_width(diagram: &Diagram, texts: Texts) -> u16 {
    let widest = tasks(diagram).map(|task| texts.actors(task, MAX_COLUMNS).width).max().unwrap_or(0);
    if widest > 0 { widest.max(head_width(ACTORS_HEAD)) } else { 0 }
}

/// Columns `label` takes with its lines after the first `hang` columns in.
fn hanging_width(label: &Label, hang: u16) -> u16 {
    let line = |(row, line): (usize, &String)| cell(text_width(line)).min(label.width) + if row == 0 { 0 } else { hang };
    label.lines.iter().enumerate().map(line).max().unwrap_or(0)
}

fn head_width(head: &str) -> u16 {
    cell(text_width(head))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::source;

    const TABLE: Fit = Fit::ALL[0];
    const STACKED: Fit = Fit::ALL[1];
    const TIGHT: Fit = Fit::ALL[2];

    fn read(body: &str) -> Diagram {
        Diagram::read(&source::prepare(&format!("journey\n{body}"))).unwrap()
    }

    fn placed(body: &str, fit: Fit, max_width: u16) -> Result<Layout, Error> {
        Layout::new(&read(body), fit, Settings::new(max_width))
    }

    /// Where the text starting with `start` goes.
    fn at(layout: &Layout, start: &str) -> Point {
        layout.texts.iter().find(|text| text.label.lines.first().is_some_and(|line| line.starts_with(start))).unwrap().at
    }

    #[test]
    fn a_task_stands_beside_its_score_and_actors_in_a_table_and_over_them_when_stacked() {
        let body = "section Work\n Make tea: 5: Me";
        let (table, stacked) = (placed(body, TABLE, 80).unwrap(), placed(body, STACKED, 80).unwrap());

        assert_eq!(
            [at(&table, "Make tea"), table.scales[0].at, at(&table, "Me")],
            [Point::new(2, 1), Point::new(12, 1), Point::new(19, 1)]
        );
        assert_eq!([at(&stacked, "Make tea"), stacked.scales[0].at], [Point::new(2, 1), Point::new(4, 2)]);
        assert_eq!((table.height, stacked.height), (2, 3));
    }

    #[test]
    fn names_and_actors_share_a_table_half_each_when_both_need_more() {
        let body = format!("{}: 5: {}", "name ".repeat(20), "actor ".repeat(20));
        let layout = placed(&body, TABLE, 60).unwrap();

        assert!(layout.width <= 60);
        assert_eq!(at(&layout, "actor").x, layout.scales[0].at.x + 7);
        assert!(layout.scales[0].at.x >= 20, "{layout:?}");
    }

    #[test]
    fn a_table_leaves_neither_names_nor_actors_under_their_least_columns() {
        let body = format!("{}: 5: {}", "name ".repeat(20), "actor ".repeat(20));
        let least = 2 * MIN_COLUMN + 2 * GAP + 5;

        assert!(placed(&body, TABLE, least).is_ok());
        assert_eq!(placed(&body, TABLE, least - 1), Err(too_wide(least, least - 1)));
    }

    #[test]
    fn a_long_word_is_kept_whole_until_the_tightest_fit() {
        let body = format!("a: 5: {}", "x".repeat(30));

        assert!(matches!(placed(&body, STACKED, 38), Err(Error::TooWide { .. })));
        assert!(placed(&body, TIGHT, 38).is_ok());
    }

    #[test]
    fn a_score_is_as_wide_as_its_marks_and_a_blank_and_its_text_after_them() {
        let width = |body: &str| scores_width(&read(body), Texts { word: 30, settings: Settings::new(80) });

        assert_eq!(["a: 3", "a: 3.5", "a: 3.7", "a: 7", "a: great", "a:: Me"].map(width), [5, 5, 9, 8, 5, 0]);
    }
}
