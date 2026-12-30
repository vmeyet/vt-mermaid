//! Gantt charts read as mermaid 12.4.1 reads them: its lexer, its grammar and its diagram db, rewritten by hand, so a
//! gantt chart means here what it means to mermaid.

#[cfg(test)]
mod agreement;
mod db;
mod grammar;
mod lexer;
mod schedule;

use std::fmt;

pub(super) use db::{Gantt, Task};
pub(super) use lexer::Weekday;

use crate::error::{Error, MAX_SOURCE_BYTES, MAX_STEPS, MAX_TASKS};
use crate::source;
use crate::source::cursor::Unexpected;

/// Longest source, most tasks read, and most days excluded days may take to walk before the gantt chart is refused.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct Limits {
    pub(super) bytes: usize,
    pub(super) tasks: usize,
    pub(super) steps: usize,
}

impl Limits {
    /// What `render` draws.
    pub(super) const DRAWN: Self = Self { bytes: MAX_SOURCE_BYTES, tasks: MAX_TASKS, steps: MAX_STEPS };
}

/// Why mermaid would refuse a gantt chart, or fail drawing it; lines are counted as mermaid counts them, once the front
/// matter, directives and comment lines are left out.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum Invalid {
    /// The source does not open with `gantt`.
    NoDiagram,
    /// The grammar allows no such token there.
    Unexpected(Unexpected),
    /// mermaid 12.4.1's grammar calls a function its db does not have.
    TopAxis { line: usize },
    /// A task's data holds tags alone.
    OnlyTags { task: String },
    /// A task's data holds more than 3 fields after its tags.
    TooManyFields { task: String, fields: usize },
    /// The first task names only its end.
    NoPrevious { task: String },
    /// `after` or `until` names no task, where mermaid takes today.
    NoTask { keyword: &'static str, ids: String },
    /// A start that is neither written as `dateFormat` says nor a date `new Date` reads.
    Date { text: String },
    /// A task still without dates after the last pass, as one starting after itself.
    Unscheduled { task: String },
}

impl fmt::Display for Invalid {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NoDiagram => write!(f, "no diagram type matches the text"),
            Self::Unexpected(unexpected) => unexpected.fmt(f),
            Self::TopAxis { line } => write!(f, "mermaid fails on topAxis, on line {line}"),
            Self::OnlyTags { task } => write!(f, "the task {task:?} holds tags alone"),
            Self::TooManyFields { task, fields } => write!(f, "the task {task:?} holds {fields} fields after its tags, over 3"),
            Self::NoPrevious { task } => write!(f, "the task {task:?} names no start and follows no task"),
            Self::NoTask { keyword, ids } => write!(f, "`{keyword}` names no task: {ids}"),
            Self::Date { text } => write!(f, "not a date: {text:?}"),
            Self::Unscheduled { task } => write!(f, "the task {task:?} has no dates"),
        }
    }
}

impl From<Invalid> for Error {
    fn from(invalid: Invalid) -> Self {
        Self::Invalid { reason: invalid.to_string() }
    }
}

/// The gantt chart in `source`, refused as mermaid refuses it or once it holds more than `limits` allow.
#[cfg(any(test, fuzzing))]
pub(super) fn parse(source: &str, limits: Limits) -> Result<Gantt, Error> {
    if source.len() > limits.bytes {
        return Err(Error::TooLong { bytes: source.len() });
    }
    read(&source::prepare(source), limits)
}

/// The gantt chart in `prepared`, refused as mermaid refuses it or once it holds more than `limits` allow.
pub(super) fn read(prepared: &source::Prepared, limits: Limits) -> Result<Gantt, Error> {
    let text = &prepared.text;
    if !source::opens_with(text, "gantt") {
        return Err(Invalid::NoDiagram.into());
    }
    let statements = grammar::parse(text, &lexer::tokens(text))?;
    db::apply(statements, limits)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A gantt chart of `tasks` tasks, each a day after the one before.
    fn tasks(tasks: usize) -> String {
        format!("gantt\n  first : 2014-01-01, 1d\n{}", "  next : 1d\n".repeat(tasks - 1))
    }

    #[test]
    fn a_gantt_chart_at_the_task_limit_is_read() {
        assert_eq!(parse(&tasks(MAX_TASKS), Limits::DRAWN).map(|gantt| gantt.tasks.len()), Ok(MAX_TASKS));
    }

    #[test]
    fn a_gantt_chart_over_the_task_limit_is_refused() {
        assert_eq!(parse(&tasks(MAX_TASKS + 1), Limits::DRAWN), Err(Error::TooManyTasks { tasks: MAX_TASKS + 1 }));
    }

    #[test]
    fn a_source_over_the_length_limit_is_refused_before_it_is_read() {
        let source = format!("gantt\n{}", " ".repeat(MAX_SOURCE_BYTES));

        assert_eq!(parse(&source, Limits::DRAWN), Err(Error::TooLong { bytes: source.len() }));
    }

    #[test]
    fn a_source_without_a_gantt_header_is_invalid() {
        assert_eq!(parse("flowchart LR\n  A --> B", Limits::DRAWN), Err(Invalid::NoDiagram.into()));
    }
}
