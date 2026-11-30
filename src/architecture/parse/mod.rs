//! Architecture diagrams read as mermaid 12.3.0 reads them: its lexer, its grammar and its diagram db, rewritten by
//! hand, so an architecture diagram means here what it means to mermaid.

mod db;
mod grammar;
mod lexer;

use std::fmt;

pub(super) use db::ArchitectureDiagram;

use crate::error::{Error, MAX_SOURCE_BYTES};
use crate::source;

/// Why mermaid would refuse an architecture diagram; lines are counted as mermaid counts them, once the front matter,
/// directives and comment lines are left out.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum Invalid {
    /// The source does not open with `architecture`.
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

/// The architecture diagram in `source`, refused as mermaid refuses it.
pub(super) fn parse(source: &str) -> Result<ArchitectureDiagram, Error> {
    if source.len() > MAX_SOURCE_BYTES {
        return Err(Error::TooLong { bytes: source.len() });
    }
    read(&source::prepare(source))
}

/// The diagram in `prepared`, refused as mermaid refuses it.
pub(super) fn read(prepared: &source::Prepared) -> Result<ArchitectureDiagram, Error> {
    let text = &prepared.text;
    if !source::opens_with(text, "architecture") {
        return Err(Invalid::NoDiagram.into());
    }
    let tokens = lexer::tokens(text)?;
    Ok(db::apply(grammar::parse(text, &tokens)?))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_source_over_the_length_limit_is_refused_before_it_is_read() {
        let source = format!("architecture-beta\n{}", " ".repeat(MAX_SOURCE_BYTES));

        assert_eq!(parse(&source), Err(Error::TooLong { bytes: source.len() }));
    }

    #[test]
    fn a_source_without_an_architecture_header_is_invalid() {
        assert_eq!(parse("flowchart LR\n  A --> B"), Err(Invalid::NoDiagram.into()));
        assert!(matches!(parse("architecture\n  service a"), Err(Error::Invalid { .. })));
    }
}
