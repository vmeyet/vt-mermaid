//! Requirement diagrams read as mermaid 12.3.0 reads them: its lexer, its grammar and its diagram db, rewritten by
//! hand, so a requirement diagram means here what it means to mermaid.

#[cfg(test)]
mod agreement;
mod db;
mod grammar;
mod lexer;

use std::fmt;

pub(super) use db::{Element, Relation, Requirement, RequirementDiagram};
pub(super) use lexer::{Direction, RelationType, RiskLevel, VerifyType};

use crate::error::Error;
use crate::source;
use crate::source::cursor::Unexpected;

pub(super) use crate::graph::Limits;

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

impl From<Invalid> for Error {
    fn from(invalid: Invalid) -> Self {
        Self::Invalid { reason: invalid.to_string() }
    }
}

/// The requirement diagram in `source`, refused as mermaid refuses it or once it holds more than `limits` allow.
#[cfg(any(test, fuzzing))]
pub(super) fn parse(source: &str, limits: Limits) -> Result<RequirementDiagram, Error> {
    if source.len() > limits.bytes {
        return Err(Error::TooLong { bytes: source.len() });
    }
    read(&source::prepare(source), limits)
}

/// The diagram in `prepared`, refused as mermaid refuses it or once it holds more than `limits` allow.
pub(super) fn read(prepared: &source::Prepared, limits: Limits) -> Result<RequirementDiagram, Error> {
    let text = &prepared.text;
    if !source::opens_with(text, "requirementDiagram") {
        return Err(Invalid::NoDiagram.into());
    }
    let statements = grammar::parse(text, &lexer::tokens(text)?)?;
    db::apply(statements, limits)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::error::{MAX_EDGES, MAX_NODES, MAX_SOURCE_BYTES};

    /// A diagram of `count` blocks, every other one an element.
    fn blocks(count: usize) -> String {
        let block = |index| if index % 2 == 0 { format!("requirement r{index} {{\n}}\n") } else { format!("element e{index} {{\n}}\n") };
        format!("requirementDiagram\n{}", (0..count).map(block).collect::<String>())
    }

    fn relations(count: usize) -> String {
        format!("requirementDiagram\n{}", "a - traces -> b\n".repeat(count))
    }

    #[test]
    fn a_diagram_at_the_node_limit_is_read() {
        let read = parse(&blocks(MAX_NODES), Limits::DRAWN).map(|diagram| diagram.requirements.len() + diagram.elements.len());

        assert_eq!(read, Ok(MAX_NODES));
    }

    #[test]
    fn a_diagram_over_the_node_limit_is_refused() {
        assert_eq!(parse(&blocks(MAX_NODES + 1), Limits::DRAWN), Err(Error::TooManyNodes { nodes: MAX_NODES + 1 }));
    }

    #[test]
    fn a_diagram_at_the_edge_limit_is_read() {
        assert_eq!(parse(&relations(MAX_EDGES), Limits::DRAWN).map(|diagram| diagram.relations.len()), Ok(MAX_EDGES));
    }

    #[test]
    fn a_diagram_over_the_edge_limit_is_refused() {
        assert_eq!(parse(&relations(MAX_EDGES + 1), Limits::DRAWN), Err(Error::TooManyEdges { edges: MAX_EDGES + 1 }));
    }

    #[test]
    fn a_source_over_the_length_limit_is_refused_before_it_is_read() {
        let source = format!("requirementDiagram\n{}", " ".repeat(MAX_SOURCE_BYTES));

        assert_eq!(parse(&source, Limits::DRAWN), Err(Error::TooLong { bytes: source.len() }));
    }

    #[test]
    fn a_source_without_a_requirement_header_is_invalid() {
        assert_eq!(parse("flowchart LR\n  A --> B", Limits::DRAWN), Err(Invalid::NoDiagram.into()));
    }
}
