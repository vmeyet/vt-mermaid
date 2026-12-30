//! Timelines read as mermaid 12.4.1 reads them: its lexer, its grammar and its diagram db, rewritten by hand, so a
//! timeline means here what it means to mermaid.

#[cfg(test)]
mod agreement;
mod db;
mod grammar;
mod lexer;

use std::fmt;

pub(super) use db::{Period, Timeline};
pub(super) use lexer::Direction;

use crate::error::{Error, MAX_EVENTS};
use crate::source;
use crate::source::cursor::Unexpected;

/// Most sections, periods and events read before the timeline is refused.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct Limits {
    /// Sections, periods and events together.
    pub(super) events: usize,
}

impl Limits {
    /// What `render` draws.
    pub(super) const DRAWN: Self = Self { events: MAX_EVENTS };
}

/// Why mermaid would refuse a timeline; lines are counted as mermaid counts them, once the front matter, directives
/// and comment lines are left out.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum Invalid {
    /// The grammar allows no such token there.
    Unexpected(Unexpected),
    /// An event comes before any period, where mermaid's db fails.
    NoPeriod { event: String },
}

impl fmt::Display for Invalid {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Unexpected(unexpected) => unexpected.fmt(f),
            Self::NoPeriod { event } => write!(f, "an event comes before any period: {event}"),
        }
    }
}

impl From<Invalid> for Error {
    fn from(invalid: Invalid) -> Self {
        Self::Invalid { reason: invalid.to_string() }
    }
}

/// The timeline in `source`, refused as mermaid refuses it or once it holds more than `limits` allow.
#[cfg(any(test, fuzzing))]
pub(super) fn parse(source: &str, limits: Limits) -> Result<Timeline, Error> {
    read(&source::prepared(source)?, limits)
}

/// The timeline in `prepared`, refused as mermaid refuses it or once it holds more than `limits` allow.
pub(super) fn read(prepared: &source::Prepared, limits: Limits) -> Result<Timeline, Error> {
    let text = &prepared.text;
    let statements = grammar::parse(text, &lexer::tokens(text))?;
    db::apply(statements, limits)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A timeline of `periods` periods, each with one event.
    fn periods(periods: usize) -> String {
        format!("timeline\n{}", (0..periods).map(|index| format!("  {index} : event\n")).collect::<String>())
    }

    #[test]
    fn a_timeline_at_the_event_limit_is_read() {
        assert_eq!(parse(&periods(MAX_EVENTS / 2), Limits::DRAWN).map(|timeline| timeline.events()), Ok(MAX_EVENTS));
    }

    #[test]
    fn a_timeline_over_the_event_limit_is_refused() {
        let source = format!("{}  section over\n", periods(MAX_EVENTS / 2));

        assert_eq!(parse(&source, Limits::DRAWN), Err(Error::TooManyEvents { events: MAX_EVENTS + 1 }));
    }

    #[test]
    fn a_source_without_a_timeline_header_is_invalid() {
        assert_eq!(
            parse("flowchart LR\n  A --> B", Limits::DRAWN),
            Err(Error::Invalid { reason: "unexpected \"flowchart LR\" on line 1".to_owned() })
        );
    }
}
