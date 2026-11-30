//! Architecture diagrams read as mermaid 12.3.0 reads them: its lexer, its grammar and its diagram db, rewritten by
//! hand, so an architecture diagram means here what it means to mermaid.

#[cfg(test)]
mod agreement;
mod db;
mod grammar;
mod lexer;

use std::fmt;

pub(super) use db::ArchitectureDiagram;

use crate::error::{Error, MAX_EDGES, MAX_NODES, MAX_SOURCE_BYTES};
use crate::source;

/// How much an architecture diagram may hold.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct Limits {
    pub(super) bytes: usize,
    /// Groups, services and junctions together, so groups nest at most this deep.
    pub(super) nodes: usize,
    pub(super) edges: usize,
}

impl Limits {
    /// What `render` reads.
    pub(super) const DRAWN: Self = Self { bytes: MAX_SOURCE_BYTES, nodes: MAX_NODES, edges: MAX_EDGES };
}

/// Why mermaid would refuse an architecture diagram; lines are counted as mermaid counts them, once the front matter,
/// directives and comment lines are left out.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum Invalid {
    /// The source does not open with `architecture`.
    NoDiagram,
    /// No token type of the lexer reads the text at that line.
    Unrecognized {
        line: usize,
    },
    /// The grammar allows no such token there.
    Unexpected {
        line: usize,
        found: String,
    },
    /// A group, a service or a junction takes an id declared before.
    Taken {
        id: String,
    },
    InItself {
        id: String,
    },
    /// What holds `id` is no group declared before it; every group is declared before the services and junctions.
    NoGroup {
        id: String,
        parent: String,
    },
    /// An edge end or an alignment member names no service or junction.
    NotANode {
        id: String,
    },
    /// An edge end crosses its group's frame (`{group}`), yet both ends are in that one group.
    SameGroup {
        id: String,
    },
    /// An alignment names a member twice.
    Repeated {
        id: String,
    },
}

impl fmt::Display for Invalid {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NoDiagram => write!(f, "no diagram type matches the text"),
            Self::Unrecognized { line } => write!(f, "unrecognized text on line {line}"),
            Self::Unexpected { line, found } => write!(f, "unexpected {found} on line {line}"),
            Self::Taken { id } => write!(f, "the id {id:?} is already in use"),
            Self::InItself { id } => write!(f, "{id:?} cannot be placed within itself"),
            Self::NoGroup { id, parent } => write!(f, "no group {parent:?} declared to hold {id:?}"),
            Self::NotANode { id } => write!(f, "{id:?} names no service or junction"),
            Self::SameGroup { id } => write!(f, "the edge end {id:?} crosses no group frame"),
            Self::Repeated { id } => write!(f, "an alignment names {id:?} twice"),
        }
    }
}

impl From<Invalid> for Error {
    fn from(invalid: Invalid) -> Self {
        Self::Invalid { reason: invalid.to_string() }
    }
}

/// The architecture diagram in `source`, refused as mermaid refuses it or once it holds more than `limits` allow.
pub(super) fn parse(source: &str, limits: Limits) -> Result<ArchitectureDiagram, Error> {
    if source.len() > limits.bytes {
        return Err(Error::TooLong { bytes: source.len() });
    }
    read(&source::prepare(source), limits)
}

/// The diagram in `prepared`, refused as mermaid refuses it or once it holds more than `limits` allow.
pub(super) fn read(prepared: &source::Prepared, limits: Limits) -> Result<ArchitectureDiagram, Error> {
    let text = &prepared.text;
    if !source::opens_with(text, "architecture") {
        return Err(Invalid::NoDiagram.into());
    }
    let tokens = lexer::tokens(text)?;
    db::apply(grammar::parse(text, &tokens)?, limits)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn services(count: usize) -> String {
        format!("architecture-beta\n{}", (0..count).map(|index| format!("  service s{index}\n")).collect::<String>())
    }

    fn nested(depth: usize) -> String {
        let groups: String = (1..depth).map(|index| format!("  group g{index} in g{}\n", index - 1)).collect();
        format!("architecture-beta\n  group g0\n{groups}")
    }

    fn edges(count: usize) -> String {
        format!("architecture-beta\n  service a\n  service b\n{}", "  a:R --> L:b\n".repeat(count))
    }

    #[test]
    fn a_diagram_at_the_node_limit_is_read() {
        assert_eq!(parse(&services(MAX_NODES), Limits::DRAWN).map(|diagram| diagram.nodes.len()), Ok(MAX_NODES));
    }

    #[test]
    fn a_diagram_over_the_node_limit_is_refused() {
        assert_eq!(parse(&services(MAX_NODES + 1), Limits::DRAWN), Err(Error::TooManyNodes { nodes: MAX_NODES + 1 }));
    }

    #[test]
    fn groups_and_junctions_count_towards_the_node_limit() {
        let source = format!("{}  group g\n  junction j\n", services(MAX_NODES - 1));

        assert_eq!(parse(&source, Limits::DRAWN), Err(Error::TooManyNodes { nodes: MAX_NODES + 1 }));
    }

    #[test]
    fn groups_nested_to_the_node_limit_are_read_and_one_more_is_refused() {
        assert_eq!(parse(&nested(MAX_NODES), Limits::DRAWN).map(|diagram| diagram.groups.len()), Ok(MAX_NODES));
        assert_eq!(parse(&nested(MAX_NODES + 1), Limits::DRAWN), Err(Error::TooManyNodes { nodes: MAX_NODES + 1 }));
    }

    #[test]
    fn a_diagram_at_the_edge_limit_is_read() {
        assert_eq!(parse(&edges(MAX_EDGES), Limits::DRAWN).map(|diagram| diagram.edges.len()), Ok(MAX_EDGES));
    }

    #[test]
    fn a_diagram_over_the_edge_limit_is_refused() {
        assert_eq!(parse(&edges(MAX_EDGES + 1), Limits::DRAWN), Err(Error::TooManyEdges { edges: MAX_EDGES + 1 }));
    }

    #[test]
    fn a_source_over_the_length_limit_is_refused_before_it_is_read() {
        let source = format!("architecture-beta\n{}", " ".repeat(MAX_SOURCE_BYTES));

        assert_eq!(parse(&source, Limits::DRAWN), Err(Error::TooLong { bytes: source.len() }));
    }

    #[test]
    fn a_source_without_an_architecture_header_is_invalid() {
        assert_eq!(parse("flowchart LR\n  A --> B", Limits::DRAWN), Err(Invalid::NoDiagram.into()));
        assert!(matches!(parse("architecture\n  service a", Limits::DRAWN), Err(Error::Invalid { .. })));
    }
}
