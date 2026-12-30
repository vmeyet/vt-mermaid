//! Pie charts read as mermaid 12.4.1 reads them: its lexer, its grammar and its diagram db, rewritten by hand, so a pie
//! chart means here what it means to mermaid.

#[cfg(test)]
mod agreement;
mod db;
mod grammar;
mod lexer;

use std::fmt;

pub(super) use db::Pie;

use crate::error::{Error, MAX_SLICES};
use crate::source;
use crate::source::cursor::Unexpected;

/// Most slices read before the pie chart is refused.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct Limits {
    pub(super) slices: usize,
}

impl Limits {
    /// What `render` draws.
    pub(super) const DRAWN: Self = Self { slices: MAX_SLICES };
}

/// Why mermaid would refuse a pie chart; lines are counted as mermaid counts them, once the front matter, directives and
/// comment lines are left out.
#[derive(Debug, Clone, PartialEq)]
pub(super) enum Invalid {
    /// No token type of the lexer reads the text at that line.
    Unrecognized {
        line: usize,
    },
    /// The grammar allows no such token there.
    Unexpected(Unexpected),
    Negative {
        label: String,
        value: f64,
    },
}

impl fmt::Display for Invalid {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Unrecognized { line } => write!(f, "unrecognized text on line {line}"),
            Self::Unexpected(unexpected) => unexpected.fmt(f),
            Self::Negative { label, value } => write!(f, "the slice {label:?} is negative: {value}"),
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

/// The pie chart in `source`, refused as mermaid refuses it or once it holds more slices than `limits` allow.
#[cfg(any(test, fuzzing))]
pub(super) fn parse(source: &str, limits: Limits) -> Result<Pie, Error> {
    read(&source::prepared(source)?, limits)
}

/// The pie chart in `prepared`, refused as mermaid refuses it or once it holds more slices than `limits` allow.
pub(super) fn read(prepared: &source::Prepared, limits: Limits) -> Result<Pie, Error> {
    let text = &prepared.text;
    db::apply(grammar::parse(text, &lexer::tokens(text)?)?, limits)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn slices(count: usize) -> String {
        format!("pie\n{}", (0..count).map(|index| format!("  \"s{index}\": 1\n")).collect::<String>())
    }

    #[test]
    fn a_pie_chart_at_the_slice_limit_is_read() {
        assert_eq!(parse(&slices(MAX_SLICES), Limits::DRAWN).map(|pie| pie.slices.len()), Ok(MAX_SLICES));
    }

    #[test]
    fn a_pie_chart_over_the_slice_limit_is_refused() {
        assert_eq!(parse(&slices(MAX_SLICES + 1), Limits::DRAWN), Err(Error::TooManySlices { slices: MAX_SLICES + 1 }));
    }

    #[test]
    fn a_source_without_a_pie_header_is_invalid() {
        assert_eq!(
            parse("flowchart LR\n  A --> B", Limits::DRAWN),
            Err(Error::Invalid { reason: "unrecognized text on line 1".to_owned() })
        );
        assert_eq!(parse("\"a\": 1", Limits::DRAWN), Err(Error::Invalid { reason: "unexpected \"\\\"a\\\"\" on line 1".to_owned() }));
    }
}
