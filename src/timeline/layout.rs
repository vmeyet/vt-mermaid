//! Where each part of a timeline goes: its periods side by side in boxed columns over their events (`across`), or one
//! under the other left of an axis, their events on its right (`down`).

use vt_canvas::{LineKind, Point, Rect, text_width};

use super::diagram::{Diagram, Period, Section};
use crate::Role;
use crate::cell::cell;
use crate::error::Error;
use crate::label::{Label, Wrap};
use crate::markup::Markup;
use crate::settings::LongWords;

/// Widest column `across` wraps texts to.
const MAX_COLUMN: usize = 24;
/// Narrowest column `across` wraps texts to, before the timeline is drawn down instead.
const MIN_COLUMN: usize = 10;
/// Columns between two columns side by side.
const GAP: usize = 2;
/// Columns a period's box takes around its text: a border and a space on each side.
const BOX_INSET: usize = 4;
/// Rows or columns of a box's border.
const BORDER: u16 = 1;
/// Widest gutter `down` gives the periods.
const MAX_GUTTER: usize = 20;
/// Columns between the gutter and the events, ` ─┼─ `.
const LEADER: usize = 5;
/// Narrowest room `down` leaves the events.
const MIN_EVENTS: usize = 10;
/// Narrowest width `down` draws in.
const MIN_WIDTH: usize = 20;
/// Columns a period stands in from its section's title in `down`.
const INDENT: usize = 2;

/// What a placement draws, each part where it goes.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(super) struct Layout {
    pub(super) width: u16,
    pub(super) height: u16,
    /// The periods' boxes.
    pub(super) boxes: Vec<Boxed>,
    pub(super) lines: Vec<Line>,
    /// Where the axis ends, in an arrow head pointing right.
    pub(super) tip: Option<Point>,
    pub(super) texts: Vec<Text>,
}

/// A period's box.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct Boxed {
    pub(super) area: Rect,
    pub(super) role: Role,
}

/// A straight line from `from` to `to`, on one row or one column.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct Line {
    pub(super) from: Point,
    pub(super) to: Point,
    pub(super) kind: LineKind,
    pub(super) role: Role,
}

/// A label's lines from `at` down, each in `width` columns from `at.x`, cut to them.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Text {
    pub(super) label: Label,
    pub(super) at: Point,
    pub(super) width: u16,
    pub(super) align: Align,
    pub(super) role: Role,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Align {
    Left,
    Centre,
}

/// How texts wrap at spaces: a word as wide as a label's kept whole, or, `tight`, each word fitted to the lines as
/// `long_words` say.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct Fit {
    pub(super) long_words: LongWords,
    pub(super) tight: bool,
}

impl Fit {
    fn wrapped(self, text: &str, columns: usize) -> Label {
        let wrap = Wrap::to(columns, self.long_words);
        Label::wrapped_as(text, Markup::None, if self.tight { wrap.tight() } else { wrap })
    }

    fn events(self, period: &Period, columns: usize) -> Vec<Label> {
        period.events.iter().map(|event| self.wrapped(event, columns)).collect()
    }

    /// Columns `section`'s title asks of each of its columns: all it needs, or, `tight`, at most `share`.
    fn title_column(self, section: &WrappedSection<'_>, share: usize) -> usize {
        let column = section.title_column();
        if self.tight { column.min(share) } else { column }
    }
}

/// The periods side by side in columns of one width: the widest text wrapped to an equal share of the width, at most
/// [`MAX_COLUMN`] and at least [`MIN_COLUMN`], and wide enough for each section's title over its columns; `tight`, a
/// title wider than its share is cut instead. An empty section takes a column.
pub(super) fn across(diagram: &Diagram, fit: Fit, max_width: u16) -> Result<Layout, Error> {
    let slots: usize = diagram.sections.iter().map(slots).sum();
    let share = ((usize::from(max_width) + GAP) / slots.max(1)).saturating_sub(GAP).clamp(MIN_COLUMN, MAX_COLUMN);
    let sections =
        wrapped(diagram, |period| Wrapped { text: fit.wrapped(&period.text, share - BOX_INSET), events: fit.events(period, share) });
    let widest = sections.iter().flat_map(|section| &section.periods).map(Wrapped::width).max().unwrap_or(share);
    let column = sections.iter().map(|section| fit.title_column(section, share)).fold(widest, usize::max);
    Columns::new(&sections, column, titled(diagram)).placed(sections).within(max_width)
}

/// The periods one under the other in a gutter at most [`MAX_GUTTER`] wide, left of an axis, their events right of
/// it wrapped to the width left; refused under [`MIN_WIDTH`] columns.
pub(super) fn down(diagram: &Diagram, fit: Fit, max_width: u16) -> Result<Layout, Error> {
    let max_width = usize::from(max_width);
    if max_width < MIN_WIDTH {
        return Err(Error::TooWide { width: MIN_WIDTH, max_width });
    }
    let indent = if titled(diagram) { INDENT } else { 0 };
    let room = MAX_GUTTER.min(max_width - LEADER - MIN_EVENTS) - indent;
    let gutter = diagram.sections.iter().flat_map(|section| &section.periods).map(|period| fit.wrapped(&period.text, room).width).max();
    let rows = Rows { indent: cell(indent), gutter: cell(indent) + gutter.unwrap_or(0), width: cell(max_width) };
    let sections = wrapped(diagram, |period| Wrapped {
        text: fit.wrapped(&period.text, room),
        events: fit.events(period, usize::from(rows.events_width())),
    });
    rows.placed(sections).within(rows.width)
}

/// A section's title and its periods' texts, wrapped.
#[derive(Debug, Clone, PartialEq, Eq)]
struct WrappedSection<'a> {
    title: Option<&'a Label>,
    series: Option<Role>,
    /// Columns it takes across.
    slots: usize,
    periods: Vec<Wrapped>,
}

impl WrappedSection<'_> {
    /// What the parts that tell it from the others are drawn for: its number, or `otherwise` when untitled.
    fn role(&self, otherwise: Role) -> Role {
        self.series.unwrap_or(otherwise)
    }

    /// Columns each of its columns needs for its title to stand whole across them.
    fn title_column(&self) -> usize {
        let Some(title) = self.title else { return 0 };
        let gaps = (self.slots - 1) * GAP;
        usize::from(title.width).saturating_sub(gaps).div_ceil(self.slots)
    }
}

/// A period's text and its events', wrapped.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Wrapped {
    text: Label,
    events: Vec<Label>,
}

impl Wrapped {
    /// Columns its box and its events need across.
    fn width(&self) -> usize {
        let events = self.events.iter().map(|event| usize::from(event.width));
        events.fold(usize::from(self.text.width) + BOX_INSET, usize::max)
    }
}

/// Each section of `diagram`, its periods wrapped by `wrap` in order.
fn wrapped(diagram: &Diagram, mut wrap: impl FnMut(&Period) -> Wrapped) -> Vec<WrappedSection<'_>> {
    let mut periods = |section: &Section| section.periods.iter().map(&mut wrap).collect();
    diagram
        .sections
        .iter()
        .map(|section| WrappedSection {
            title: section.title.as_ref(),
            series: section.series,
            slots: slots(section),
            periods: periods(section),
        })
        .collect()
}

/// How `across` places periods: in columns `width` wide, under a row of section titles when there are some, in boxes
/// `box_height` tall.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Columns {
    width: u16,
    top: u16,
    box_height: u16,
}

impl Columns {
    fn new(sections: &[WrappedSection<'_>], width: usize, titled: bool) -> Self {
        let tallest = sections.iter().flat_map(|section| &section.periods).map(|period| period.text.height()).max();
        Self { width: cell(width), top: u16::from(titled), box_height: tallest.map_or(0, |height| height + 2 * BORDER) }
    }

    fn axis(self) -> u16 {
        self.top + self.box_height
    }

    /// Where the column `slot` columns from the left starts.
    fn x(self, slot: usize) -> u16 {
        cell(slot * (usize::from(self.width) + GAP))
    }

    /// Columns `slots` columns take side by side.
    fn span(self, slots: usize) -> u16 {
        self.x(slots).saturating_sub(cell(GAP))
    }

    fn placed(self, sections: Vec<WrappedSection<'_>>) -> Layout {
        let mut layout = Layout::default();
        let mut slot = 0;
        for section in sections {
            if let Some(title) = section.title {
                layout =
                    layout.with(section_title(title, Point::new(self.x(slot), 0), self.span(section.slots), section.role(Role::Group)));
            }
            let border = section.role(Role::Node);
            for (index, period) in section.periods.into_iter().enumerate() {
                layout = layout.with(self.period(period, self.x(slot + index), border));
            }
            slot += section.slots;
        }
        if layout.boxes.is_empty() {
            return layout.finished();
        }
        let end = Point::new(self.span(slot) - 1, self.axis());
        let axis =
            Layout { lines: vec![Line::edge(Point::new(0, self.axis()), end, LineKind::Light)], tip: Some(end), ..Layout::default() };
        layout.with(axis).finished()
    }

    /// A period's box with its text in the middle, a line down to the axis and past it, then its events under it.
    fn period(self, period: Wrapped, x: u16, border: Role) -> Layout {
        let middle = x + self.width / 2;
        let inside = self.box_height - 2 * BORDER;
        let text_top = self.top + BORDER + (inside - period.text.height()) / 2;
        let below_axis = Point::new(middle, self.axis() + 1);
        let mut texts = vec![Text::centred(period.text, Point::new(x + cell(BOX_INSET / 2), text_top), self.width - cell(BOX_INSET))];
        let mut y = self.axis() + 2;
        for event in period.events {
            let next = y.saturating_add(event.height() + 1);
            texts.push(Text::centred(event, Point::new(x, y), self.width));
            y = next;
        }
        Layout {
            boxes: vec![Boxed { area: Rect::new(x, self.top, self.width, self.box_height), role: border }],
            lines: vec![
                Line::edge(Point::new(middle, self.axis() - 1), Point::new(middle, self.axis()), LineKind::Light),
                Line::edge(Point::new(middle, self.axis()), below_axis, LineKind::Dashed),
            ],
            texts,
            ..Layout::default()
        }
    }
}

/// A section's title from `at`, cut to its `span` of columns, then a rule to their end.
fn section_title(title: &Label, at: Point, span: u16, role: Role) -> Layout {
    let rule = at.x + title.width + 1;
    let end = at.x + span - 1;
    let rules = (rule <= end).then(|| Line { from: Point::new(rule, at.y), to: Point::new(end, at.y), kind: LineKind::Light, role });
    Layout { lines: rules.into_iter().collect(), texts: vec![Text::title(title, at, span, role)], ..Layout::default() }
}

/// How `down` places periods: each from `indent`, in a gutter `gutter` wide, its events right of the axis within
/// `width`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Rows {
    indent: u16,
    gutter: u16,
    width: u16,
}

impl Rows {
    fn axis(self) -> u16 {
        self.gutter + 2
    }

    fn events_x(self) -> u16 {
        self.gutter + cell(LEADER)
    }

    /// Columns the events wrap to.
    fn events_width(self) -> u16 {
        self.width.saturating_sub(self.events_x())
    }

    /// Each section's title on a row of its own, then its periods a row apart along an axis of their own.
    fn placed(self, sections: Vec<WrappedSection<'_>>) -> Layout {
        let mut layout = Layout::default();
        let mut y: u16 = 0;
        for section in sections {
            if let Some(title) = section.title {
                layout = layout.with(Layout {
                    texts: vec![Text::title(title, Point::new(0, y), self.width, section.role(Role::Group))],
                    ..Layout::default()
                });
                y = y.saturating_add(1);
            }
            let (first, mut last) = (y, y);
            let drawn = !section.periods.is_empty();
            let line = section.role(Role::Edge);
            for (index, period) in section.periods.into_iter().enumerate() {
                last = y.saturating_add(u16::from(index > 0));
                let placed = self.period(period, last, line).finished();
                y = placed.height.max(last + 1);
                layout = layout.with(placed);
            }
            if drawn {
                layout = layout.with(Layout {
                    lines: vec![Line::solid(Point::new(self.axis(), first), Point::new(self.axis(), last), line)],
                    ..Layout::default()
                });
            }
        }
        layout.finished()
    }

    /// A period's text in the gutter, a line from it across the axis, then its events one under the other.
    fn period(self, period: Wrapped, y: u16, line: Role) -> Layout {
        let leader = self.indent + first_line_width(&period.text) + 1;
        let mut texts = vec![Text::left(period.text, Point::new(self.indent, y), self.gutter - self.indent)];
        let mut event_y = y;
        for event in period.events {
            let next = event_y.saturating_add(event.height());
            texts.push(Text::left(event, Point::new(self.events_x(), event_y), self.events_width()));
            event_y = next;
        }
        Layout { lines: vec![Line::solid(Point::new(leader, y), Point::new(self.axis() + 1, y), line)], texts, ..Layout::default() }
    }
}

impl Layout {
    /// The same with the parts of `other` too.
    fn with(mut self, other: Self) -> Self {
        self.boxes.extend(other.boxes);
        self.lines.extend(other.lines);
        self.tip = self.tip.or(other.tip);
        self.texts.extend(other.texts);
        self
    }

    /// The same, refused when wider than `max_width`.
    fn within(self, max_width: u16) -> Result<Self, Error> {
        if self.width > max_width {
            return Err(Error::TooWide { width: usize::from(self.width), max_width: usize::from(max_width) });
        }
        Ok(self)
    }

    /// The same, as wide and as tall as its parts.
    fn finished(self) -> Self {
        let texts = self.texts.iter().map(|text| (text.at.x + text.label.width, text.at.y.saturating_add(text.label.height())));
        let lines = self.lines.iter().map(|line| (line.to.x + 1, line.to.y + 1));
        let boxes = self.boxes.iter().map(|boxed| (boxed.area.x + boxed.area.width, boxed.area.y + boxed.area.height));
        let (width, height) =
            texts.chain(lines).chain(boxes).fold((0, 0), |(width, height), (right, bottom)| (width.max(right), height.max(bottom)));
        Self { width, height, ..self }
    }
}

impl Line {
    fn edge(from: Point, to: Point, kind: LineKind) -> Self {
        Self { from, to, kind, role: Role::Edge }
    }

    fn solid(from: Point, to: Point, role: Role) -> Self {
        Self { from, to, kind: LineKind::Light, role }
    }
}

impl Text {
    /// A section's title from `at`, cut to `width` columns.
    fn title(title: &Label, at: Point, width: u16, role: Role) -> Self {
        Self { label: Label { width: title.width.min(width), ..title.clone() }, at, width, align: Align::Left, role }
    }

    fn centred(label: Label, at: Point, width: u16) -> Self {
        Self { label, at, width, align: Align::Centre, role: Role::Label }
    }

    fn left(label: Label, at: Point, width: u16) -> Self {
        Self { label, at, width, align: Align::Left, role: Role::Label }
    }
}

/// Columns of the first line of `label`, as it is drawn.
fn first_line_width(label: &Label) -> u16 {
    cell(label.first_line().map_or(0, |line| text_width(line.text))).min(label.width)
}

fn titled(diagram: &Diagram) -> bool {
    diagram.sections.iter().any(|section| section.title.is_some())
}

/// Columns a section takes side by side: one for each period, and one when it has a title and no period.
fn slots(section: &Section) -> usize {
    if section.title.is_some() { section.periods.len().max(1) } else { section.periods.len() }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::source;

    const LOOSE: Fit = Fit { long_words: LongWords::Break, tight: false };

    fn diagram(source: &str) -> Diagram {
        Diagram::read(&source::prepare(source)).unwrap()
    }

    fn texts(layout: &Layout, role: Role) -> Vec<&Text> {
        layout.texts.iter().filter(|text| text.role == role && text.label.lines.iter().all(|line| !line.is_empty())).collect()
    }

    #[test]
    fn a_column_is_as_wide_as_its_widest_text() {
        let layout = across(&diagram("timeline\n  2002 : LinkedIn\n  2004 : Facebook"), LOOSE, 80).unwrap();

        assert_eq!(layout.boxes.iter().map(|boxed| boxed.area.width).collect::<Vec<_>>(), [8, 8]);
    }

    #[test]
    fn columns_share_the_width_up_to_24_columns() {
        let events = ": twenty-four columns wide twenty-four columns wide\n";
        let source = format!("timeline\n  a {events}  b {events}  c {events}  d {events}");

        let wide = across(&diagram(&source), LOOSE, 1_000).unwrap();
        let shared = across(&diagram(&source), LOOSE, 80).unwrap();

        assert_eq!(wide.boxes[0].area.width, 24);
        assert!(shared.boxes[0].area.width <= 18 && shared.width <= 80, "{shared:?}");
    }

    #[test]
    fn an_empty_section_takes_a_column_of_its_own() {
        let layout = across(&diagram("timeline\n  section a\n  1 : x\n  section empty\n  section b\n  2 : y"), LOOSE, 80).unwrap();

        assert_eq!(layout.boxes.iter().map(|boxed| boxed.area.x).collect::<Vec<_>>(), [0, 14]);
    }

    #[test]
    fn across_every_event_stands_under_its_period() {
        let layout = across(&diagram("timeline\n  2002 : LinkedIn\n  2004 : Facebook : Google\n  2005 : YouTube"), LOOSE, 80).unwrap();

        let columns: Vec<(u16, u16)> = layout.boxes.iter().map(|boxed| (boxed.area.x, boxed.area.x + boxed.area.width)).collect();
        let below = layout.boxes[0].area.y + layout.boxes[0].area.height;
        let events: Vec<usize> = texts(&layout, Role::Label)
            .into_iter()
            .filter(|text| text.at.y > below)
            .map(|text| columns.iter().position(|&(left, right)| left <= text.at.x && text.at.x + text.label.width <= right).unwrap())
            .collect();
        assert_eq!(events, [0, 1, 1, 2]);
    }

    #[test]
    fn down_every_event_stands_right_of_its_period_before_the_next() {
        let layout = down(&diagram("timeline\n  2002 : LinkedIn\n  2004 : Facebook : Google\n  2005 : YouTube"), LOOSE, 80).unwrap();

        let rows: Vec<(u16, u16)> = texts(&layout, Role::Label).iter().map(|text| (text.at.x, text.at.y)).collect();
        assert_eq!(rows, [(0, 0), (9, 0), (0, 2), (9, 2), (9, 3), (0, 5), (9, 5)]);
    }

    #[test]
    fn down_wraps_the_events_to_the_width_the_gutter_leaves() {
        let layout = down(&diagram("timeline\n  2002 : a long event that wraps to the width left"), LOOSE, 30).unwrap();

        let event = &texts(&layout, Role::Label)[1];
        assert_eq!((event.at.x, event.width), (9, 21));
        assert!(event.label.width <= 21 && event.label.height() > 1);
    }

    #[test]
    fn down_is_too_wide_under_20_columns() {
        assert_eq!(down(&diagram("timeline\n  2002 : a"), LOOSE, 19), Err(Error::TooWide { width: 20, max_width: 19 }));
    }

    #[test]
    fn a_section_title_widens_the_columns_it_spans_to_stand_whole() {
        let layout =
            across(&diagram("timeline\n  section A title over two columns\n  1 : x\n  2 : y\n  section b\n  3 : z"), LOOSE, 80).unwrap();

        let title = texts(&layout, Role::Series(0))[0];
        assert_eq!((title.label.width, title.width), (24, 24));
        assert_eq!(layout.boxes.iter().map(|boxed| boxed.area.width).collect::<Vec<_>>(), [11, 11, 11]);
    }

    #[test]
    fn a_section_title_wider_than_the_width_is_too_wide_across() {
        let source = "timeline\n  section A section title far wider than forty columns\n  1 : x";

        assert_eq!(across(&diagram(source), LOOSE, 40), Err(Error::TooWide { width: 44, max_width: 40 }));
    }

    #[test]
    fn a_tight_fit_cuts_a_section_title_to_its_share_of_the_width() {
        let tight = Fit { tight: true, ..LOOSE };
        let layout = across(&diagram("timeline\n  section A section title far wider than forty columns\n  1 : x"), tight, 40).unwrap();

        let title = texts(&layout, Role::Series(0))[0];
        assert_eq!((title.label.width, layout.width), (24, 24));
    }

    #[test]
    fn a_section_s_title_and_boxes_or_its_axis_are_drawn_for_its_number_and_its_texts_as_labels() {
        let source = diagram("timeline\n  section a\n  1 : x\n  section b\n  2 : y");
        let (across, down) = (across(&source, LOOSE, 80).unwrap(), down(&source, LOOSE, 80).unwrap());

        let numbers = [Role::Series(0), Role::Series(1)];
        assert_eq!(across.boxes.iter().map(|boxed| boxed.role).collect::<Vec<_>>(), numbers);
        for layout in [&across, &down] {
            assert_eq!(numbers.map(|number| texts(layout, number).len()), [1, 1]);
            assert_eq!(texts(layout, Role::Label).len(), 4);
        }
        assert!(down.lines.iter().all(|line| numbers.contains(&line.role)), "{down:?}");
    }

    #[test]
    fn a_timeline_without_sections_numbers_nothing() {
        let layout = across(&diagram("timeline\n  1 : x\n  2 : y"), LOOSE, 80).unwrap();

        assert!(layout.boxes.iter().all(|boxed| boxed.role == Role::Node));
        assert!(layout.lines.iter().all(|line| line.role == Role::Edge));
    }
}
