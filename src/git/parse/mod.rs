//! Git graphs read as mermaid 12.3.0 reads them: its lexer and its grammar, rewritten by hand, so a git graph means
//! here what it means to mermaid.

#[cfg(test)]
mod agreement;
mod db;
mod grammar;
mod lexer;

use std::fmt;

use db::Statement;

use crate::error::{Error, MAX_SOURCE_BYTES};
use crate::source;

/// Why mermaid would refuse a git graph; lines are counted as mermaid counts them, once the front matter, directives
/// and comment lines are left out.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum Invalid {
    /// The source does not open with `gitGraph`.
    NoDiagram,
    /// No token type of the lexer reads the text at that line.
    Unrecognized { line: usize },
    /// The grammar allows no such token there.
    Unexpected { line: usize, found: String },
}

impl fmt::Display for Invalid {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NoDiagram => write!(f, "no diagram type matches the text"),
            Self::Unrecognized { line } => write!(f, "unrecognized text on line {line}"),
            Self::Unexpected { line, found } => write!(f, "unexpected {found} on line {line}"),
        }
    }
}

impl From<Invalid> for Error {
    fn from(invalid: Invalid) -> Self {
        Self::Invalid { reason: invalid.to_string() }
    }
}

/// The statements of the git graph in `source`, refused as mermaid's parser refuses it or once it is over
/// [`MAX_SOURCE_BYTES`].
fn parse(source: &str) -> Result<Vec<Statement>, Error> {
    let text = &source::prepared(source)?.text;
    if !source::opens_with(text, "gitGraph") {
        return Err(Invalid::NoDiagram.into());
    }
    Ok(grammar::parse(text, &lexer::tokens(text)?)?)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_source_over_the_length_limit_is_refused_before_it_is_read() {
        let source = format!("gitGraph\n{}", " ".repeat(MAX_SOURCE_BYTES));

        assert_eq!(parse(&source), Err(Error::TooLong { bytes: source.len() }));
    }

    #[test]
    fn a_source_without_a_git_graph_header_is_invalid() {
        assert_eq!(parse("flowchart LR\n  A --> B"), Err(Invalid::NoDiagram.into()));
    }
}
