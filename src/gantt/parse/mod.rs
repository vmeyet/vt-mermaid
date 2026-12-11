//! Gantt charts read as mermaid 12.3.0 reads them: its lexer and its grammar, rewritten by hand, so a gantt chart
//! means here what it means to mermaid.

#[cfg(test)]
mod agreement;
mod db;
mod grammar;
mod lexer;

use std::fmt;

use db::Statement;

use crate::error::{Error, MAX_SOURCE_BYTES};
use crate::source;

/// Why mermaid would refuse a gantt chart; lines are counted as mermaid counts them, once the front matter, directives
/// and comment lines are left out.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum Invalid {
    /// The source does not open with `gantt`.
    NoDiagram,
    /// The grammar allows no such token there.
    Unexpected { line: usize, found: String },
    /// mermaid 12.3.0's grammar calls a function its db does not have.
    TopAxis { line: usize },
}

impl fmt::Display for Invalid {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NoDiagram => write!(f, "no diagram type matches the text"),
            Self::Unexpected { line, found } => write!(f, "unexpected {found} on line {line}"),
            Self::TopAxis { line } => write!(f, "mermaid fails on topAxis, on line {line}"),
        }
    }
}

impl From<Invalid> for Error {
    fn from(invalid: Invalid) -> Self {
        Self::Invalid { reason: invalid.to_string() }
    }
}

/// The statements of the gantt chart in `source`, refused as mermaid's parser refuses it or once it is over
/// [`MAX_SOURCE_BYTES`].
fn parse(source: &str) -> Result<Vec<Statement>, Error> {
    let text = &source::prepared(source)?.text;
    if !source::opens_with(text, "gantt") {
        return Err(Invalid::NoDiagram.into());
    }
    Ok(grammar::parse(text, &lexer::tokens(text))?)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_source_over_the_length_limit_is_refused_before_it_is_read() {
        let source = format!("gantt\n{}", " ".repeat(MAX_SOURCE_BYTES));

        assert_eq!(parse(&source), Err(Error::TooLong { bytes: source.len() }));
    }

    #[test]
    fn a_source_without_a_gantt_header_is_invalid() {
        assert_eq!(parse("flowchart LR\n  A --> B"), Err(Invalid::NoDiagram.into()));
    }
}
