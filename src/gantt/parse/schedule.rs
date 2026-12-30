//! Mermaid's `getTasks`: each task's start and end, worked out in passes over the tasks as `compileTasks` does, so a
//! task may start after one written later.

use std::collections::HashMap;

use super::Invalid;
use super::db::{Start, Task, Written};
use crate::error::Error;
use crate::gantt::time::{DateFormat, Duration, Excludes, Pushed, SkippedDays, Time};
use crate::source::lexer::until;
use crate::source::{is_space, is_word};

/// Most passes over the tasks, as `getTasks` makes: one, then up to 10 more while a task has no dates.
const PASSES: usize = 11;

/// The settings a task's dates are read and pushed with, as the db holds them once every statement is read.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Calendar {
    pub(super) format: DateFormat,
    pub(super) excludes: Excludes,
    /// Whether an end written as a date takes that whole day in, `inclusiveEndDates`.
    pub(super) inclusive: bool,
}

/// A task's dates so far: none until a pass works them out.
#[derive(Debug, Clone, Copy, Default)]
struct Dates {
    start: Option<Time>,
    end: Option<Time>,
    drawn_end: Option<Time>,
    /// Whether a pass gave it a start and an end, which no later pass undoes.
    dated: bool,
}

/// The tasks `written` with their dates, refused when one names no task, a date `calendar` cannot read, or still has no
/// dates after the last pass, or once excluded days take more than `steps` to walk.
pub(super) fn schedule(written: &[Written], calendar: &Calendar, steps: usize) -> Result<Vec<Task>, Error> {
    let by_id = written.iter().enumerate().map(|(at, task)| (task.id.as_str(), at)).collect();
    let skipped = SkippedDays::new(&calendar.excludes, &calendar.format)?;
    let schedule = Schedule { written, calendar, by_id, skipped, day: DateFormat::new("YYYY-MM-DD")? };
    let mut dates = vec![Dates::default(); written.len()];
    let mut walked = 0;
    for _ in 0..PASSES {
        for at in 0..written.len() {
            let task = schedule.dated(at, &dates, steps.saturating_sub(walked))?;
            walked += task.walked;
            dates[at] = task.dates;
        }
        if dates.iter().all(|dates| dates.dated) {
            break;
        }
    }
    written.iter().zip(dates).map(|(task, dates)| scheduled(task, dates)).collect()
}

/// The tasks a pass reads, each found by its id: the last task written with it.
struct Schedule<'a> {
    written: &'a [Written],
    calendar: &'a Calendar,
    by_id: HashMap<&'a str, usize>,
    skipped: SkippedDays,
    /// `YYYY-MM-DD`: an end written so is not pushed.
    day: DateFormat,
}

/// A task's dates after a pass, and the days its excluded days took to walk.
struct Dated {
    dates: Dates,
    walked: usize,
}

impl Schedule<'_> {
    /// The dates of the task at `at` once a pass reaches it, other tasks having `dates` so far, as `compileTask` works
    /// them out.
    fn dated(&self, at: usize, dates: &[Dates], steps_left: usize) -> Result<Dated, Error> {
        let task = &self.written[at];
        let start = match &task.start {
            Start::Previous(id) => dates[self.by_id[id.as_str()]].end,
            Start::Text(text) => self.start(text, dates)?.or(dates[at].start),
        };
        let mut pass = Dated { dates: Dates { start, ..dates[at] }, walked: 0 };
        let Some(start) = start else { return Ok(pass) };
        pass.dates.end = self.end(start, &task.end, dates)?;
        let Some(end) = pass.dates.end else { return Ok(pass) };
        let Pushed { end, drawn_end, steps } = self.pushed(start, end, &task.end, steps_left)?;
        pass.dates = Dates { end: Some(end), drawn_end, dated: true, ..pass.dates };
        pass.walked = steps;
        Ok(pass)
    }

    /// A task's start as `getStartDate` reads it: a number of milliseconds under `dateFormat x` or `X`, the latest end
    /// of the tasks `after` names, a date as `dateFormat` writes it, or else as `new Date` reads it.
    fn start(&self, text: &str, dates: &[Dates]) -> Result<Option<Time>, Error> {
        let format = &self.calendar.format;
        if format.is_timestamp() && !text.is_empty() && text.bytes().all(|byte| byte.is_ascii_digit()) {
            return text.parse().ok().and_then(Time::from_millis).map(Some).ok_or_else(|| not_a_date(text));
        }
        if let Some(ids) = ids_after(text, "after") {
            let after = self.places(&ids, "after")?.reduce(|latest, at| if later(dates[at].end, dates[latest].end) { at } else { latest });
            return Ok(after.and_then(|at| dates[at].end));
        }
        format.read(text).or_else(|| Time::from_text(text)).map(Some).ok_or_else(|| not_a_date(text))
    }

    /// A task's end as `getEndDate` reads it from `start`: the earliest start of the tasks `until` names, a date as
    /// `dateFormat` writes it, a day later when end dates are inclusive, or a duration after `start`, `start` itself
    /// when the text is neither.
    fn end(&self, start: Time, text: &str, dates: &[Dates]) -> Result<Option<Time>, Error> {
        if let Some(ids) = ids_after(text, "until") {
            let until = self
                .places(&ids, "until")?
                .reduce(|earliest, at| if later(dates[earliest].start, dates[at].start) { at } else { earliest });
            return Ok(until.and_then(|at| dates[at].start));
        }
        if let Some(end) = self.calendar.format.read(text) {
            return if self.calendar.inclusive { end.add_days(1) } else { Ok(end) }.map(Some);
        }
        Duration::parse(text).map_or(Ok(start), |duration| start.add(duration)).map(Some)
    }

    /// The tasks `ids` names, by place; refused when it names none, where mermaid takes today.
    fn places(&self, ids: &[&str], keyword: &'static str) -> Result<impl Iterator<Item = usize>, Invalid> {
        let known: Vec<usize> = ids.iter().filter_map(|id| self.by_id.get(id).copied()).collect();
        if known.is_empty() {
            return Err(Invalid::NoTask { keyword, ids: ids.join(" ") });
        }
        Ok(known.into_iter())
    }

    /// `end` pushed past the days `excludes` skips, as `checkTaskDates` does, unless the end is written `YYYY-MM-DD`.
    fn pushed(&self, start: Time, end: Time, end_text: &str, steps_left: usize) -> Result<Pushed, Error> {
        if self.day.read(end_text).is_some() {
            return Ok(Pushed { end, drawn_end: None, steps: 0 });
        }
        self.skipped.push(start, end, steps_left)
    }
}

/// The ids `keyword` names in `text`, as `^keyword\s+(?<ids>[\d\w- ]+)` reads them: none when it does not match.
fn ids_after<'t>(text: &'t str, keyword: &str) -> Option<Vec<&'t str>> {
    let after = text.strip_prefix(keyword)?;
    let rest = after.trim_start_matches(is_space);
    let ids = &rest[..until(rest, |char| !is_word(char) && char != '-' && char != ' ')];
    (rest.len() < after.len() && !ids.is_empty()).then(|| ids.split(' ').filter(|id| !id.is_empty()).collect())
}

/// Whether `time` is later than `than`, false when either is none, as JavaScript compares an undefined date.
fn later(time: Option<Time>, than: Option<Time>) -> bool {
    matches!((time, than), (Some(time), Some(than)) if time > than)
}

fn not_a_date(text: &str) -> Error {
    Invalid::Date { text: text.to_owned() }.into()
}

fn scheduled(task: &Written, dates: Dates) -> Result<Task, Error> {
    let (Some(start), Some(end), true) = (dates.start, dates.end, dates.dated) else {
        return Err(Invalid::Unscheduled { task: task.name.clone() }.into());
    };
    Ok(Task {
        id: task.id.clone(),
        name: task.name.clone(),
        section: task.section,
        start,
        end,
        drawn_end: dates.drawn_end,
        tags: task.tags,
    })
}

#[cfg(test)]
mod tests {
    use super::super::{Limits, parse};
    use super::*;

    const JAN_1: i64 = 1_388_534_400_000;
    const DAY: i64 = 86_400_000;

    /// Each task's start and end, in days from 2014-01-01.
    fn days(source: &str) -> Result<Vec<(i64, i64)>, Error> {
        let days = |time: Time| (time.millis() - JAN_1) / DAY;
        parse(&format!("gantt\n  dateFormat YYYY-MM-DD\n{source}"), Limits::DRAWN)
            .map(|gantt| gantt.tasks.iter().map(|task| (days(task.start), days(task.end))).collect())
    }

    #[test]
    fn after_starts_at_the_latest_end_of_the_tasks_it_names_leaving_unknown_ids_out() {
        let source = "  a : a1, 2014-01-01, 3d\n  b : b1, 2014-01-01, 1d\n  c : after b1 a1 zz, 1d\n";

        assert_eq!(days(source).map(|days| days[2]), Ok((3, 4)));
    }

    #[test]
    fn until_ends_at_the_earliest_start_of_the_tasks_it_names() {
        let source = "  a : a1, 2014-01-05, 1d\n  b : b1, 2014-01-03, 1d\n  c : 2014-01-01, until a1 b1\n";

        assert_eq!(days(source).map(|days| days[2]), Ok((0, 2)));
    }

    #[test]
    fn after_or_until_naming_no_task_is_invalid_where_mermaid_takes_today() {
        let after = days("  a : after x y, 1d\n");
        let until = days("  a : 2014-01-01, until x\n");

        assert_eq!(after, Err(Invalid::NoTask { keyword: "after", ids: "x y".to_owned() }.into()));
        assert_eq!(until, Err(Invalid::NoTask { keyword: "until", ids: "x".to_owned() }.into()));
        assert_eq!(after.unwrap_err().to_string(), "the diagram does not parse: `after` names no task: x y");
    }

    #[test]
    fn a_task_may_start_after_one_written_later() {
        assert_eq!(days("  a : a1, after b1, 1d\n  b : b1, 2014-01-10, 2d\n"), Ok(vec![(11, 12), (9, 11)]));
    }

    #[test]
    fn a_task_takes_the_ends_known_in_the_first_pass_that_dates_it_as_mermaid() {
        let source = "  a : a1, 2014-01-01, 1d\n  b : b1, after a1 c1, 1d\n  c : c1, 2014-01-10, 1d\n";

        assert_eq!(days(source).map(|days| days[1]), Ok((1, 2)));
    }

    #[test]
    fn tasks_starting_after_each_other_have_no_dates_after_the_last_pass() {
        let refused = days("  a : a1, after b1, 1d\n  b : b1, after a1, 1d\n");

        assert_eq!(refused, Err(Invalid::Unscheduled { task: "a ".to_owned() }.into()));
    }

    #[test]
    fn an_end_neither_a_date_nor_a_duration_ends_the_task_where_it_starts() {
        assert_eq!(days("  a : 2014-01-01, soon\n"), Ok(vec![(0, 0)]));
    }

    #[test]
    fn a_start_the_date_format_cannot_read_is_read_as_new_date_reads_it_or_refused() {
        assert_eq!(days("  a : 2014-01-02T00:00, 1d\n"), Ok(vec![(1, 2)]));
        assert_eq!(days("  a : 2014-1-2, 1d\n"), Ok(vec![(1, 2)]));
        assert_eq!(days("  a : 2014-13-2, 1d\n"), Err(Invalid::Date { text: "2014-13-2".to_owned() }.into()));
    }

    #[test]
    fn an_end_written_as_a_date_takes_that_day_in_with_inclusive_end_dates() {
        assert_eq!(days("  inclusiveEndDates\n  a : 2014-01-01, 2014-01-03\n"), Ok(vec![(0, 3)]));
    }

    #[test]
    fn under_a_timestamp_format_a_start_is_milliseconds_and_an_end_seconds_as_mermaid() {
        let gantt = parse("gantt\n  dateFormat X\n  a : 1000, 2\n", Limits::DRAWN);

        assert_eq!(gantt.map(|gantt| (gantt.tasks[0].start.millis(), gantt.tasks[0].end.millis())), Ok((1000, 2000)));
    }

    #[test]
    fn excluded_days_push_an_end_unless_it_is_written_as_a_day() {
        let source = "  excludes weekends\n  a : 2014-01-03, 3d\n  b : 2014-01-03, 2014-01-07\n";

        assert_eq!(days(source), Ok(vec![(2, 7), (2, 6)]));
    }

    #[test]
    fn the_end_drawn_stops_before_the_first_excluded_day_pushing_it() {
        let drawn_end = parse("gantt\n  excludes weekends\n  a : 2014-01-03, 1d\n", Limits::DRAWN).map(|gantt| gantt.tasks[0].drawn_end);

        assert_eq!(drawn_end, Ok(Time::from_text("2014-01-04")));
    }

    #[test]
    fn walking_excluded_days_is_refused_once_it_takes_every_step() {
        let source = "gantt\n  excludes weekends\n  a : 2014-01-03, 3d\n";

        assert!(parse(source, Limits { steps: 5, ..Limits::DRAWN }).is_ok());
        assert_eq!(parse(source, Limits { steps: 4, ..Limits::DRAWN }), Err(Error::TooComplex));
    }

    #[test]
    fn after_and_until_read_ids_up_to_a_character_no_id_holds() {
        assert_eq!(ids_after("after a-1 b_2.c", "after"), Some(vec!["a-1", "b_2"]));
        assert_eq!(ids_after("after\ta", "after"), Some(vec!["a"]));
        assert_eq!(ids_after("aftera", "after"), None);
        assert_eq!(ids_after("After a", "after"), None);
    }
}
