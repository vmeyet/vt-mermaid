//! Requirement diagrams read as mermaid 12.3.0 reads them: its lexer and its grammar, rewritten by hand, so a
//! requirement diagram means here what it means to mermaid.

#[cfg(test)]
mod agreement;
mod db;
mod grammar;
mod lexer;

use std::fmt;

use crate::source;
use crate::source::cursor::Unexpected;

/// Why mermaid would refuse a requirement diagram; lines are counted as mermaid counts them, once the front matter,
/// directives and comment lines are left out.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum Invalid {
    /// The source does not open with `requirementDiagram`.
    NoDiagram,
    /// No rule of the lexer reads the text at that line.
    Unrecognized { line: usize },
    /// The grammar allows no such token there.
    Unexpected(Unexpected),
}

impl fmt::Display for Invalid {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NoDiagram => write!(f, "no diagram type matches the text"),
            Self::Unrecognized { line } => write!(f, "unrecognized text on line {line}"),
            Self::Unexpected(unexpected) => unexpected.fmt(f),
        }
    }
}

impl From<Unexpected> for Invalid {
    fn from(unexpected: Unexpected) -> Self {
        Self::Unexpected(unexpected)
    }
}

/// The statements of the requirement diagram in `source`, refused as mermaid refuses it.
fn parse(source: &str) -> Result<Vec<db::Statement>, Invalid> {
    let text = source::prepare(source).text;
    if !source::opens_with(&text, "requirementDiagram") {
        return Err(Invalid::NoDiagram);
    }
    grammar::parse(&text, &lexer::tokens(&text)?)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_source_without_a_requirement_header_is_invalid() {
        assert_eq!(parse("flowchart LR\n  A --> B"), Err(Invalid::NoDiagram));
    }
}
