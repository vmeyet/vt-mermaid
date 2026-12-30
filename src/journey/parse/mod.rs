//! User journeys read as mermaid 12.4.1 reads them: its lexer, its grammar and its diagram db, rewritten by hand, so a
//! journey means here what it means to mermaid.

#[cfg(test)]
mod agreement;
mod db;
mod grammar;
mod lexer;
mod score;

use std::fmt;

pub(super) use db::{Journey, Task};
pub(super) use score::Score;

use crate::error::{Error, MAX_TASKS};
use crate::source;
use crate::source::cursor::Unexpected;

/// Most tasks read before the journey is refused.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct Limits {
    pub(super) tasks: usize,
}

impl Limits {
    /// What `render` draws.
    pub(super) const DRAWN: Self = Self { tasks: MAX_TASKS };
}

/// Why mermaid would refuse a journey; lines are counted as mermaid counts them, once the front matter, directives and
/// comment lines are left out.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum Invalid {
    /// The grammar allows no such token there.
    Unexpected(Unexpected),
}

impl fmt::Display for Invalid {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Unexpected(unexpected) => unexpected.fmt(f),
        }
    }
}

impl From<Unexpected> for Invalid {
    fn from(unexpected: Unexpected) -> Self {
        Self::Unexpected(unexpected)
    }
}

impl From<Invalid> for Error {
    fn from(invalid: Invalid) -> Self {
        Self::Invalid { reason: invalid.to_string() }
    }
}

/// The journey in `source`, refused as mermaid refuses it or once it holds more tasks than `limits` allow.
#[cfg(any(test, fuzzing))]
pub(super) fn parse(source: &str, limits: Limits) -> Result<Journey, Error> {
    read(&source::prepared(source)?, limits)
}

/// The journey in `prepared`, refused as mermaid refuses it or once it holds more tasks than `limits` allow.
pub(super) fn read(prepared: &source::Prepared, limits: Limits) -> Result<Journey, Error> {
    let text = &prepared.text;
    let statements = grammar::parse(text, &lexer::tokens(text)).map_err(Invalid::from)?;
    db::apply(statements, limits)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tasks(count: usize) -> String {
        format!("journey\n{}", "  task: 5: Me\n".repeat(count))
    }

    #[test]
    fn a_journey_at_the_task_limit_is_read() {
        assert_eq!(parse(&tasks(MAX_TASKS), Limits::DRAWN).map(|journey| journey.tasks.len()), Ok(MAX_TASKS));
    }

    #[test]
    fn a_journey_over_the_task_limit_is_refused() {
        assert_eq!(parse(&tasks(MAX_TASKS + 1), Limits::DRAWN), Err(Error::TooManyTasks { tasks: MAX_TASKS + 1 }));
    }

    #[test]
    fn a_source_without_a_journey_header_is_invalid() {
        assert_eq!(
            parse("flowchart LR\n  A --> B", Limits::DRAWN),
            Err(Error::Invalid { reason: "unexpected \"flowchart LR\" on line 1".to_owned() })
        );
    }
}
