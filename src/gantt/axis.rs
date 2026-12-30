//! The time axis under a gantt chart's bars: the column each moment falls in, and the ticks of the finest interval of
//! d3's whose labels fit side by side.

use std::ops::Range;

use super::parse::Weekday;
use super::time::{self, DAY, Time, Unit, ceil_multiple};
use crate::label::Label;
use crate::markup::Markup;

/// Columns between two tick labels.
const GAP: u16 = 2;
/// Eighths into its cell a bar may start at, as `█`, `▐` and `▕` draw it: the right-aligned blocks between them are
/// missing from many terminal fonts.
const STARTS: [u32; 3] = [0, 4, 7];
/// Unit boundaries an interval walks for each tick it may draw before it is given up: a day ticks at least once a
/// month.
const WALK_PER_TICK: usize = 64;

/// Fewest ticks that tell a scale.
const FEWEST_TICKS: usize = 2;
/// Labels tried when no two ticks fit as `axisFormat` writes them: the time in a span under this many milliseconds, else
/// the date.
const CLOCK_SPAN: i64 = 2 * DAY;
const CLOCK_FORMAT: &str = "%H:%M:%S";
const DATE_FORMAT: &str = "%Y-%m-%d";

/// d3's time scale's intervals, finest first, with 2 weeks between its week and its month, millisecond steps under a
/// second and year steps past a year.
const INTERVALS: [Interval; 35] = [
    Interval::new(Unit::Millisecond, 1),
    Interval::new(Unit::Millisecond, 2),
    Interval::new(Unit::Millisecond, 5),
    Interval::new(Unit::Millisecond, 10),
    Interval::new(Unit::Millisecond, 20),
    Interval::new(Unit::Millisecond, 50),
    Interval::new(Unit::Millisecond, 100),
    Interval::new(Unit::Millisecond, 200),
    Interval::new(Unit::Millisecond, 500),
    Interval::new(Unit::Second, 1),
    Interval::new(Unit::Second, 5),
    Interval::new(Unit::Second, 15),
    Interval::new(Unit::Second, 30),
    Interval::new(Unit::Minute, 1),
    Interval::new(Unit::Minute, 5),
    Interval::new(Unit::Minute, 15),
    Interval::new(Unit::Minute, 30),
    Interval::new(Unit::Hour, 1),
    Interval::new(Unit::Hour, 3),
    Interval::new(Unit::Hour, 6),
    Interval::new(Unit::Hour, 12),
    Interval::new(Unit::Day, 1),
    Interval::new(Unit::Day, 2),
    Interval::new(Unit::Week, 1),
    Interval::new(Unit::Week, 2),
    Interval::new(Unit::Month, 1),
    Interval::new(Unit::Month, 3),
    Interval::new(Unit::Year, 1),
    Interval::new(Unit::Year, 2),
    Interval::new(Unit::Year, 5),
    Interval::new(Unit::Year, 10),
    Interval::new(Unit::Year, 100),
    Interval::new(Unit::Year, 1000),
    Interval::new(Unit::Year, 5000),
    Interval::new(Unit::Year, 10_000),
];

/// From the earliest start to the latest end of a gantt chart's tasks, `vert` markers included.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct Span {
    pub(super) start: Time,
    pub(super) end: Time,
}

/// `span` laid over `columns` columns from column `x`, to an eighth of a column.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct Scale {
    pub(super) span: Span,
    pub(super) x: u16,
    pub(super) columns: u16,
}

impl Scale {
    /// Eighths of a column from the left of the canvas to `time`.
    fn eighths(self, time: Time) -> u32 {
        let (start, end) = (self.span.start.millis(), self.span.end.millis());
        let eighths = 8 * i128::from(self.columns);
        let along = if end == start { 0 } else { i128::from(time.millis() - start) * eighths / i128::from(end - start) };
        8 * u32::from(self.x) + u32::try_from(along.clamp(0, eighths)).unwrap_or_default()
    }

    /// The eighths a bar from `start` to `end` fills: one at least, and its first cell to its end when it starts inside
    /// it, at the nearest of [`STARTS`].
    pub(super) fn fill(self, start: Time, end: Time) -> Range<u32> {
        let last = 8 * u32::from(self.x + self.columns);
        let from = drawable_start(self.eighths(start)).min(last - 1);
        let to = self.eighths(end).max(from.next_multiple_of(8)).max(from + 1).min(last);
        from..to
    }

    /// The column `time` falls in.
    pub(super) fn column(self, time: Time) -> u16 {
        self.column_of_eighth(self.eighths(time))
    }

    /// The column the eighth `eighths` from the left falls in, the last one at the end.
    pub(super) fn column_of_eighth(self, eighths: u32) -> u16 {
        u16::try_from(eighths / 8).unwrap_or(u16::MAX).min(self.x + self.columns - 1)
    }
}

/// `eighths` moved within its cell to the nearest of [`STARTS`].
fn drawable_start(eighths: u32) -> u32 {
    let offset = eighths % 8;
    eighths - offset + STARTS.into_iter().min_by_key(|start| start.abs_diff(offset)).unwrap_or(0)
}

/// How the axis labels its ticks.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Axis {
    /// d3's `timeFormat` directives.
    pub(super) format: String,
    /// The interval `tickInterval` asks for.
    pub(super) interval: Option<Interval>,
    /// The day weeks start on.
    pub(super) weekday: Weekday,
}

/// A tick on the axis at `column`, its label under it from `x`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Tick {
    pub(super) column: u16,
    pub(super) x: u16,
    pub(super) label: Label,
}

/// The ticks of the finest interval whose labels fit `width` columns, [`GAP`] apart, and which has two ticks at least:
/// from the one `tickInterval` asks for, then those coarser, then any, then labelled with the whole date or time, as
/// `axisFormat` may name every tick alike; else a lone tick, at the start when no interval has one.
pub(super) fn ticks(axis: &Axis, scale: Scale, width: u16) -> Vec<Tick> {
    let most = usize::from(width / (GAP + 1)) + 1;
    let finest = |intervals: &[Interval], format: &str, fewest: usize| {
        intervals
            .iter()
            .filter_map(|interval| interval.ticks(scale.span, axis.weekday, most).filter(|times| times.len() >= fewest))
            .find_map(|times| fitted(&times, format, scale, width))
    };
    let coarser = INTERVALS.into_iter().filter(|interval| axis.interval.is_none_or(|asked| interval.millis() > asked.millis()));
    let asked: Vec<Interval> = axis.interval.into_iter().chain(coarser).collect();
    let whole = if scale.span.end.millis() - scale.span.start.millis() < CLOCK_SPAN { CLOCK_FORMAT } else { DATE_FORMAT };
    finest(&asked, &axis.format, FEWEST_TICKS)
        .or_else(|| finest(&INTERVALS, &axis.format, FEWEST_TICKS))
        .or_else(|| finest(&INTERVALS, whole, FEWEST_TICKS))
        .or_else(|| finest(&asked, &axis.format, 1))
        .or_else(|| fitted(&[scale.span.start], &axis.format, scale, width))
        .unwrap_or_default()
}

/// Where a text `text_width` columns wide starts centred under `column`, moved to stay within `width`; none when it is
/// wider.
pub(super) fn centred_under(column: u16, text_width: u16, width: u16) -> Option<u16> {
    let room = width.checked_sub(text_width)?;
    Some(column.saturating_sub(text_width.saturating_sub(1) / 2).min(room))
}

/// A tick at each of `times` labelled as `format` says; none when two labels come closer than [`GAP`], or two side by
/// side read the same and so tell nothing apart.
fn fitted(times: &[Time], format: &str, scale: Scale, width: u16) -> Option<Vec<Tick>> {
    let mut ticks: Vec<Tick> = Vec::with_capacity(times.len());
    for &time in times {
        let column = scale.column(time);
        if ticks.last().is_some_and(|last| column <= last.column) {
            return None;
        }
        let label = Label::as_written(&time::label(format, time), Markup::None);
        let x = centred_under(column, label.width, width)?;
        if ticks.last().is_some_and(|last| x < last.x + last.label.width + GAP || last.label == label) {
            return None;
        }
        ticks.push(Tick { column, x, label });
    }
    Some(ticks)
}

/// A tick every `step` units, as d3's `interval.every(step)` places them.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct Interval {
    unit: Unit,
    step: i64,
}

impl Interval {
    const fn new(unit: Unit, step: i64) -> Self {
        Self { unit, step }
    }

    /// The interval `tickInterval` writes, as mermaid reads it: a whole number from 1, then a unit up to `month`.
    pub(super) fn read(text: &str) -> Option<Self> {
        let digits = text.find(|char: char| !char.is_ascii_digit())?;
        let (count, unit) = text.split_at(digits);
        let step = count.parse().ok().filter(|_| !count.starts_with('0'))?;
        let unit = match unit {
            "millisecond" => Unit::Millisecond,
            "second" => Unit::Second,
            "minute" => Unit::Minute,
            "hour" => Unit::Hour,
            "day" => Unit::Day,
            "week" => Unit::Week,
            "month" => Unit::Month,
            _ => return None,
        };
        Some(Self { unit, step })
    }

    /// About how long it lasts, to order intervals.
    fn millis(self) -> i64 {
        self.unit.millis().saturating_mul(self.step)
    }

    /// Its ticks within `span`, weeks starting on `weekday`; none once there are more than `most`.
    fn ticks(self, span: Span, weekday: Weekday, most: usize) -> Option<Vec<Time>> {
        let rough = (span.end.millis() - span.start.millis()) / self.millis();
        if usize::try_from(rough).is_ok_and(|rough| rough > 2 * most + 2) {
            return None;
        }
        let mut ticks = Vec::new();
        let mut next = self.first(span.start, weekday);
        for _ in 0..most.saturating_add(2).saturating_mul(WALK_PER_TICK) {
            let Some(at) = next.filter(|&at| at <= span.end) else { return Some(ticks) };
            if self.marks(at, weekday) {
                if ticks.len() == most {
                    return None;
                }
                ticks.push(at);
            }
            next = self.after(at);
        }
        None
    }

    /// The first start of its unit at `start` or after: of its step for milliseconds and years.
    fn first(self, start: Time, weekday: Weekday) -> Option<Time> {
        match self.unit {
            Unit::Millisecond => Time::from_millis(ceil_multiple(start.millis(), self.step)),
            Unit::Year => Time::year_start(ceil_multiple(start.ceil(Unit::Year, weekday.number())?.civil().year, self.step)),
            unit => start.ceil(unit, weekday.number()),
        }
    }

    /// The start after `at`: a step later for milliseconds and years, a unit later for the others.
    fn after(self, at: Time) -> Option<Time> {
        match self.unit {
            Unit::Millisecond | Unit::Year => at.later(self.unit, self.step),
            unit => at.later(unit, 1),
        }
    }

    /// Whether the start `at` is ticked: its field a multiple of the step, which starts again each day for hours,
    /// each month for days, each year for months; weeks counted from 1970.
    fn marks(self, at: Time, weekday: Weekday) -> bool {
        let field = match self.unit {
            Unit::Millisecond | Unit::Year => return true,
            Unit::Second => at.civil().second,
            Unit::Minute => at.civil().minute,
            Unit::Hour => at.civil().hour,
            Unit::Day => at.civil().day - 1,
            Unit::Week => weeks_since_1970(at, weekday),
            Unit::Month => at.civil().month - 1,
        };
        field % self.step == 0
    }
}

/// Weeks starting on `weekday` between the one 1970-01-01, a Thursday, falls in and `at`'s, as d3's `count` counts them.
fn weeks_since_1970(at: Time, weekday: Weekday) -> i64 {
    let week = |days: i64| (days + 4 - weekday.number()).div_euclid(7);
    week(at.millis().div_euclid(DAY)) - week(0)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(iso: &str) -> Time {
        Time::from_text(iso).unwrap()
    }

    fn span(start: &str, end: &str) -> Span {
        Span { start: at(start), end: at(end) }
    }

    fn written(times: &[Time]) -> Vec<String> {
        times.iter().map(|&time| time::label("%Y-%m-%d", time)).collect()
    }

    fn axis(format: &str, interval: Option<&str>) -> Axis {
        Axis { format: format.to_owned(), interval: interval.and_then(Interval::read), weekday: Weekday::default() }
    }

    fn labels(ticks: &[Tick]) -> Vec<(u16, &str)> {
        ticks.iter().map(|tick| (tick.x, tick.label.lines[0].as_str())).collect()
    }

    #[test]
    fn a_tick_interval_is_a_whole_number_from_1_then_a_unit_up_to_a_month() {
        assert_eq!(Interval::read("15minute"), Some(Interval::new(Unit::Minute, 15)));
        assert_eq!(Interval::read("1month"), Some(Interval::new(Unit::Month, 1)));
        assert_eq!([Interval::read("01day"), Interval::read("0day"), Interval::read("1decade"), Interval::read("1 day")], [None; 4]);
    }

    #[test]
    fn days_every_2_start_again_on_the_first_of_each_month() {
        let ticks = Interval::new(Unit::Day, 2).ticks(span("2014-01-29T12:00", "2014-02-03"), Weekday::Sunday, 10).unwrap();

        assert_eq!(written(&ticks), ["2014-01-31", "2014-02-01", "2014-02-03"]);
    }

    #[test]
    fn weeks_start_on_the_weekday_set() {
        let span = span("2014-01-01", "2014-01-15");

        assert_eq!(written(&Interval::new(Unit::Week, 1).ticks(span, Weekday::Sunday, 10).unwrap()), ["2014-01-05", "2014-01-12"]);
        assert_eq!(written(&Interval::new(Unit::Week, 1).ticks(span, Weekday::Monday, 10).unwrap()), ["2014-01-06", "2014-01-13"]);
    }

    #[test]
    fn months_every_3_fall_on_quarters_and_years_on_multiples_of_their_step() {
        let quarters = Interval::new(Unit::Month, 3).ticks(span("2014-02-01", "2014-12-31"), Weekday::Sunday, 10).unwrap();
        let decades = Interval::new(Unit::Year, 10).ticks(span("2001-01-01", "2031-01-01"), Weekday::Sunday, 10).unwrap();

        assert_eq!(written(&quarters), ["2014-04-01", "2014-07-01", "2014-10-01"]);
        assert_eq!(written(&decades), ["2010-01-01", "2020-01-01", "2030-01-01"]);
    }

    #[test]
    fn an_interval_with_more_ticks_than_allowed_gives_none() {
        assert_eq!(Interval::new(Unit::Day, 1).ticks(span("2014-01-01", "2014-01-05"), Weekday::Sunday, 4), None);
    }

    #[test]
    fn the_finest_interval_whose_labels_fit_is_drawn() {
        let scale = Scale { span: span("2014-01-01", "2014-01-28T12:00"), x: 0, columns: 60 };

        assert_eq!(labels(&ticks(&axis("%d", None), scale, 60)).len(), 14);
        assert_eq!(labels(&ticks(&axis("%m-%d", None), scale, 60)), [(6, "01-05"), (22, "01-12"), (37, "01-19"), (52, "01-26")]);
    }

    #[test]
    fn a_tick_interval_too_fine_to_fit_gives_way_to_a_coarser_one() {
        let scale = Scale { span: span("2014-01-01", "2014-01-29"), x: 0, columns: 28 };

        assert_eq!(labels(&ticks(&axis("%d", Some("1week")), scale, 28)).len(), 4);
        assert_eq!(labels(&ticks(&axis("%m-%d", Some("1day")), scale, 28)), [(2, "01-05"), (9, "01-12"), (16, "01-19"), (23, "01-26")]);
    }

    #[test]
    fn an_interval_whose_labels_repeat_gives_way_to_a_coarser_one() {
        let scale = Scale { span: span("2014-01-01", "2014-01-02"), x: 0, columns: 60 };

        assert_eq!(labels(&ticks(&axis("%Y-%m-%d", None), scale, 60)), [(0, "2014-01-01"), (50, "2014-01-02")]);
    }

    #[test]
    fn weeks_two_apart_come_before_months() {
        let scale = Scale { span: span("2014-01-01", "2014-02-20"), x: 0, columns: 60 };

        assert_eq!(labels(&ticks(&axis("%Y-%m-%d", None), scale, 60)), [(9, "2014-01-12"), (26, "2014-01-26"), (42, "2014-02-09")]);
    }

    #[test]
    fn a_tick_interval_with_a_lone_tick_gives_way_to_a_finer_one() {
        let scale = Scale { span: span("2014-01-01", "2014-01-02"), x: 0, columns: 20 };

        assert_eq!(labels(&ticks(&axis("%H", Some("1month")), scale, 20)), [(0, "00"), (10, "12"), (18, "00")]);
    }

    #[test]
    fn ticks_an_axis_format_names_alike_are_labelled_with_the_whole_date_or_time() {
        let years = Scale { span: span("0202-12-01", "2024-12-08"), x: 0, columns: 60 };
        let minutes = Scale { span: span("2014-01-01", "2014-01-01T00:02"), x: 0, columns: 30 };

        assert_eq!(labels(&ticks(&axis("%m-%d", None), years, 60)), [(22, "1000-01-01"), (50, "2000-01-01")]);
        assert_eq!(labels(&ticks(&axis("%L", None), minutes, 30)), [(0, "00:00:00"), (12, "00:01:00"), (22, "00:02:00")]);
    }

    #[test]
    fn a_span_no_interval_fits_has_a_lone_tick_at_its_start() {
        let scale = Scale { span: span("2014-01-06", "2014-01-31"), x: 0, columns: 13 };

        assert_eq!(labels(&ticks(&axis("%Y-%m-%d", None), scale, 13)), [(0, "2014-01-06")]);
    }

    #[test]
    fn a_label_stays_within_the_width_and_a_wider_one_has_no_place() {
        assert_eq!([centred_under(0, 5, 20), centred_under(19, 5, 20), centred_under(10, 5, 20)], [Some(0), Some(15), Some(8)]);
        assert_eq!(centred_under(3, 21, 20), None);
    }

    #[test]
    fn a_bar_fills_at_least_an_eighth_within_the_scale() {
        let scale = Scale { span: span("2014-01-01", "2014-01-11"), x: 2, columns: 10 };

        assert_eq!(scale.fill(at("2014-01-02"), at("2014-01-04")), 24..40);
        assert_eq!(scale.fill(at("2014-01-11"), at("2014-01-11")), 95..96);
    }

    #[test]
    fn a_bar_starts_at_the_edge_the_middle_or_the_last_eighth_of_its_cell_and_fills_it_to_its_end() {
        let scale = Scale { span: span("2014-01-01", "2014-01-09"), x: 0, columns: 8 };

        assert_eq!(scale.fill(at("2014-01-02T06:00"), at("2014-01-05")), 8..32);
        assert_eq!(scale.fill(at("2014-01-02T09:00"), at("2014-01-02T12:00")), 12..16);
        assert_eq!(scale.fill(at("2014-01-02T20:00"), at("2014-01-05")), 15..32);
    }
}
