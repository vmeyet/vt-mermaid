//! Mermaid's gantt db (`ganttDb.js`): what each statement sets or adds, and each task as `addTask` reads its data,
//! before [`schedule`](super::schedule) works its dates out.

use super::lexer::{Setting, Weekday};
use super::schedule::{self, Calendar};
use super::{Invalid, Limits};
use crate::error::Error;
use crate::gantt::time::{DateFormat, Excludes, Time, Weekend};
use crate::source::is_space;

/// A gantt chart as mermaid's renderer gets it from the db, its tasks' dates worked out.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(in crate::gantt) struct Gantt {
    /// The last `title`'s text.
    pub(in crate::gantt) title: Option<String>,
    /// The last `dateFormat`, as written.
    pub(in crate::gantt) date_format: String,
    /// The last `axisFormat`, as written.
    pub(in crate::gantt) axis_format: Option<String>,
    /// The last `tickInterval`, as written.
    pub(in crate::gantt) tick_interval: Option<String>,
    pub(in crate::gantt) weekday: Weekday,
    /// In the order written, a name written twice kept twice.
    pub(in crate::gantt) sections: Vec<String>,
    /// In the order written.
    pub(in crate::gantt) tasks: Vec<Task>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(in crate::gantt) struct Task {
    /// As written, or `task<n>` for the n-th task without one.
    pub(in crate::gantt) id: String,
    /// As written, the spaces before its `:` kept.
    pub(in crate::gantt) name: String,
    /// The index of the last section written before it; none before the first.
    pub(in crate::gantt) section: Option<usize>,
    pub(in crate::gantt) start: Time,
    /// Pushed past the days `excludes` skips.
    pub(in crate::gantt) end: Time,
    /// The end drawn: before the first excluded day pushed it; none when no day was walked.
    pub(in crate::gantt) drawn_end: Option<Time>,
    pub(in crate::gantt) tags: Tags,
}

/// The words a task's data may open with, in any order.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub(in crate::gantt) struct Tags {
    pub(in crate::gantt) active: bool,
    pub(in crate::gantt) done: bool,
    pub(in crate::gantt) crit: bool,
    pub(in crate::gantt) milestone: bool,
    pub(in crate::gantt) vert: bool,
}

/// What a statement of the grammar hands the db.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum Statement {
    /// A setting and its value as written.
    Setting(Setting, String),
    InclusiveEndDates,
    Weekday(Weekday),
    Weekend(Weekend),
    Title(String),
    Section(String),
    /// A task's name and its data, after the `:`.
    Task {
        name: String,
        data: String,
    },
}

/// A task as `addTask` keeps it, before its dates are worked out.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Written {
    pub(super) id: String,
    pub(super) name: String,
    pub(super) section: Option<usize>,
    pub(super) tags: Tags,
    pub(super) start: Start,
    /// The end date, the duration or `until …`, trimmed.
    pub(super) end: String,
}

/// Where a task starts, as its data says.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum Start {
    /// At the end of the task with the id of the one written before it.
    Previous(String),
    /// At the date or `after …` written, trimmed.
    Text(String),
}

/// The gantt chart `statements` make, refused once they add more tasks or walk more days than `limits` allow.
pub(super) fn apply(statements: Vec<Statement>, limits: Limits) -> Result<Gantt, Error> {
    let mut gantt = Gantt {
        title: None,
        date_format: String::new(),
        axis_format: None,
        tick_interval: None,
        weekday: Weekday::default(),
        sections: Vec::new(),
        tasks: Vec::new(),
    };
    let mut excludes = Excludes::default();
    let mut inclusive = false;
    let mut written: Vec<Written> = Vec::new();
    let mut unnamed = 0;
    for statement in statements {
        match statement {
            Statement::Setting(Setting::DateFormat, text) => gantt.date_format = text,
            Statement::Setting(Setting::AxisFormat, text) => gantt.axis_format = Some(text),
            Statement::Setting(Setting::TickInterval, text) => gantt.tick_interval = Some(text),
            Statement::Setting(Setting::Excludes, text) => excludes.excluded = merged(&excludes.excluded, &text),
            Statement::Setting(Setting::Includes, text) => excludes.included = merged(&excludes.included, &text),
            Statement::Setting(Setting::TodayMarker, _) => {}
            Statement::InclusiveEndDates => inclusive = true,
            Statement::Weekday(weekday) => gantt.weekday = weekday,
            Statement::Weekend(weekend) => excludes.weekend = weekend,
            Statement::Title(title) => gantt.title = Some(title),
            Statement::Section(name) => gantt.sections.push(name),
            Statement::Task { name, data } => {
                if written.len() == limits.tasks {
                    return Err(Error::TooManyTasks { tasks: written.len() + 1 });
                }
                let data = Data::read(&name, &data)?;
                let id = data.id.clone().unwrap_or_else(|| {
                    unnamed += 1;
                    format!("task{unnamed}")
                });
                let task = Written::new(id, name, data, gantt.sections.len().checked_sub(1), written.last())?;
                written.push(task);
            }
        }
    }
    let calendar = Calendar { format: DateFormat::new(&gantt.date_format)?, excludes, inclusive };
    gantt.tasks = schedule::schedule(&written, &calendar, limits.steps)?;
    Ok(gantt)
}

/// `words` with the words of `text` after them, lowercased and split at spaces and commas, each kept once, as
/// `mergeTokens` does.
fn merged(words: &[String], text: &str) -> Vec<String> {
    let mut merged = words.to_vec();
    for word in text.to_lowercase().split(|char| is_space(char) || char == ',').filter(|word| !word.is_empty()) {
        if !merged.iter().any(|kept| kept == word) {
            merged.push(word.to_owned());
        }
    }
    merged
}

/// A task's data as `parseData` reads it: its tags first, then 1 to 3 fields split at commas and trimmed, the id first
/// of 3 and the start before the end of 2 or 3.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Data {
    tags: Tags,
    id: Option<String>,
    start: Option<String>,
    end: String,
}

impl Data {
    fn read(task: &str, data: &str) -> Result<Self, Invalid> {
        let split: Vec<&str> = data.split(',').collect();
        let (mut tags, mut fields) = (Tags::default(), split.as_slice());
        while let Some(with) = fields.first().and_then(|field| tags.with(field)) {
            (tags, fields) = (with, &fields[1..]);
        }
        let trimmed = |field: &str| field.trim_matches(is_space).to_owned();
        match fields {
            [] => Err(Invalid::OnlyTags { task: task.to_owned() }),
            [end] => Ok(Self { tags, id: None, start: None, end: trimmed(end) }),
            [start, end] => Ok(Self { tags, id: None, start: Some(trimmed(start)), end: trimmed(end) }),
            [id, start, end] => Ok(Self { tags, id: Some(trimmed(id)), start: Some(trimmed(start)), end: trimmed(end) }),
            more => Err(Invalid::TooManyFields { task: task.to_owned(), fields: more.len() }),
        }
    }
}

impl Tags {
    /// These tags and the one `field` names, none when it names none.
    fn with(self, field: &str) -> Option<Self> {
        Some(match field.trim_matches(is_space) {
            "active" => Self { active: true, ..self },
            "done" => Self { done: true, ..self },
            "crit" => Self { crit: true, ..self },
            "milestone" => Self { milestone: true, ..self },
            "vert" => Self { vert: true, ..self },
            _ => return None,
        })
    }
}

impl Written {
    /// The task `data` writes in `section`, after `previous`.
    fn new(id: String, name: String, data: Data, section: Option<usize>, previous: Option<&Self>) -> Result<Self, Invalid> {
        let start = match (data.start, previous) {
            (Some(start), _) => Start::Text(start),
            (None, Some(previous)) => Start::Previous(previous.id.clone()),
            (None, None) => return Err(Invalid::NoPrevious { task: name }),
        };
        Ok(Self { id, name, section, tags: data.tags, start, end: data.end })
    }
}

#[cfg(test)]
mod tests {
    use super::super::parse;
    use super::*;

    fn read(source: &str) -> Result<Gantt, Error> {
        parse(&format!("gantt\n  dateFormat YYYY-MM-DD\n{source}"), Limits::DRAWN)
    }

    fn ids(source: &str) -> Result<Vec<String>, Error> {
        read(source).map(|gantt| gantt.tasks.into_iter().map(|task| task.id).collect())
    }

    #[test]
    fn tags_open_the_data_in_any_order() {
        let tags = read("  a : crit , done, milestone, 2014-01-01, 1d\n").map(|gantt| gantt.tasks[0].tags);

        assert_eq!(tags, Ok(Tags { done: true, crit: true, milestone: true, ..Tags::default() }));
    }

    #[test]
    fn a_tag_after_the_first_field_is_a_field() {
        let data = Data::read("a", " a1, done, 1d");

        assert_eq!(data, Ok(Data { tags: Tags::default(), id: Some("a1".into()), start: Some("done".into()), end: "1d".into() }));
    }

    #[test]
    fn data_of_tags_alone_or_of_more_than_3_fields_is_invalid() {
        assert_eq!(read("  a : done, vert\n"), Err(Invalid::OnlyTags { task: "a ".to_owned() }.into()));
        assert_eq!(read("  a : a1, 2014-01-01, 1d, x\n"), Err(Invalid::TooManyFields { task: "a ".to_owned(), fields: 4 }.into()));
    }

    #[test]
    fn tasks_without_an_id_are_numbered_apart_from_those_with_one() {
        assert_eq!(
            ids("  a : 2014-01-01, 1d\n  b : b1, 2014-01-01, 1d\n  c : 1d\n"),
            Ok(vec!["task1".into(), "b1".into(), "task2".into()])
        );
    }

    #[test]
    fn a_task_naming_only_its_end_starts_where_the_task_before_it_ends() {
        let dates = read("  a : 2014-01-01, 2d\n  b : 1d\n").map(|gantt| (gantt.tasks[1].start, gantt.tasks[0].end));

        assert!(dates.is_ok_and(|(start, end)| start == end));
        assert_eq!(read("  b : 1d\n"), Err(Invalid::NoPrevious { task: "b ".to_owned() }.into()));
    }

    #[test]
    fn a_task_belongs_to_the_last_section_written_before_it() {
        let sections = read("  a : 2014-01-01, 1d\n  section s\n  section t\n  b : 1d\n")
            .map(|gantt| gantt.tasks.iter().map(|task| task.section).collect::<Vec<_>>());

        assert_eq!(sections, Ok(vec![None, Some(1)]));
    }

    #[test]
    fn the_last_title_axis_format_tick_interval_and_weekday_count() {
        let gantt =
            read("  title a\n  title b\n  axisFormat %d\n  axisFormat %m \n  tickInterval 1day\n  weekday monday\n  weekday friday\n");

        assert_eq!(
            gantt.map(|gantt| (gantt.title, gantt.axis_format, gantt.tick_interval, gantt.weekday)),
            Ok((Some("b".to_owned()), Some("%m ".to_owned()), Some("1day".to_owned()), Weekday::Friday))
        );
    }

    #[test]
    fn excluded_and_included_words_are_lowercased_split_at_spaces_and_commas_and_kept_once() {
        assert_eq!(merged(&["weekends".to_owned()], "Weekends,  MONDAY,2014-01-08 "), ["weekends", "monday", "2014-01-08"]);
    }

    #[test]
    fn the_last_date_format_reads_every_date() {
        let start =
            parse("gantt\n  a : 06.01.2014, 1d\n  dateFormat DD.MM.YYYY\n", Limits::DRAWN).map(|gantt| gantt.tasks[0].start.millis());

        assert_eq!(start, Ok(1_388_966_400_000));
    }

    #[test]
    fn a_date_format_holding_a_token_not_read_is_refused() {
        assert!(matches!(parse("gantt\n  dateFormat YYYY-Q\n", Limits::DRAWN), Err(Error::Invalid { .. })));
    }

    #[test]
    fn today_marker_and_click_are_read_and_left_out() {
        assert!(read("  todayMarker off\n  a : a1, 2014-01-01, 1d\n  click a1 href \"https://x\"\n").is_ok());
    }

    #[test]
    fn tasks_count_towards_the_limit_and_the_first_over_it_is_refused() {
        let limits = Limits { tasks: 1, ..Limits::DRAWN };
        let source = "gantt\n  a : 2014-01-01, 1d\n";

        assert!(parse(source, limits).is_ok());
        assert_eq!(parse(&format!("{source}  b : 1d\n"), limits), Err(Error::TooManyTasks { tasks: 2 }));
    }
}
