//! Flowcharts read as mermaid 12.4.1 reads them: its preparation of the text, its lexer, its grammar and its diagram
//! db, rewritten by hand, so a flowchart means here what it means to mermaid.

#[cfg(test)]
mod agreement;
mod db;
mod grammar;
mod lexer;
mod link;
mod prepare;
mod shapes;

use std::fmt;

use crate::source;
pub(super) use crate::source::is_space;

pub(super) use db::{Edge, Flowchart, Subgraph};
pub(super) use lexer::Direction;
pub(super) use link::{Arrow, Stroke};

use crate::error::Error;

pub(super) use crate::graph::Limits;

/// Why mermaid would refuse a flowchart; lines are counted as mermaid counts them in its own errors, once the front
/// matter, directives and comment lines are left out.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum Invalid {
    /// The source opens no diagram mermaid knows.
    NoDiagram,
    /// No rule of the lexer reads the text at that line.
    Unrecognized { line: usize },
    /// A `subgraph` with neither id nor title.
    UntitledSubgraph,
    /// A block names a shape mermaid does not have.
    Shape { name: String },
    /// A block is not the YAML mermaid reads.
    ShapeData,
    /// A `linkStyle` names an edge that is not there.
    LinkStyle { index: String },
    /// On a grid, a node or a subgraph whose `row` or `column` is not a whole number.
    Place { id: String, coordinate: &'static str },
}

impl fmt::Display for Invalid {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NoDiagram => write!(f, "no diagram type matches the text"),
            Self::Unrecognized { line } => write!(f, "unrecognized text on line {line}"),
            Self::UntitledSubgraph => write!(f, "a subgraph has neither an id nor a title"),
            Self::Shape { name } => write!(f, "no such shape: {name}"),
            Self::ShapeData => write!(f, "a node's @{{ }} block is not valid YAML"),
            Self::LinkStyle { index } => write!(f, "linkStyle {index} names no edge"),
            Self::Place { id, coordinate } => write!(f, "the {coordinate} of {id} on the grid is not a whole number"),
        }
    }
}

impl From<Invalid> for Error {
    fn from(invalid: Invalid) -> Self {
        Self::Invalid { reason: invalid.to_string() }
    }
}

/// The flowchart in `source`, refused as mermaid refuses it or once it holds more than `limits` allow.
#[cfg(any(test, fuzzing))]
pub(super) fn parse(source: &str, limits: Limits) -> Result<Flowchart, Error> {
    if source.len() > limits.bytes {
        return Err(Error::TooLong { bytes: source.len() });
    }
    let prepared = source::prepare(source);
    source::grid::check_placements(&prepared.config)?;
    read(&prepared, limits)
}

/// The flowchart in `prepared`, refused as mermaid refuses it or once it holds more than `limits` allow.
pub(super) fn read(prepared: &source::Prepared, limits: Limits) -> Result<Flowchart, Error> {
    let prepared = prepare::prepare(prepared);
    let text = prepared.text;
    if !source::opens_with(&text, "graph") && !source::opens_with(&text, "flowchart") {
        return Err(Invalid::NoDiagram.into());
    }
    let tokens = lexer::tokens(&text)?;
    grammar::parse(&text, &tokens, limits, prepared.config)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::error::{MAX_EDGES, MAX_NODES, MAX_SOURCE_BYTES};

    fn nodes(count: usize) -> String {
        format!("flowchart LR\n{}", (0..count).map(|index| format!("  n{index}\n")).collect::<String>())
    }

    #[test]
    fn a_flowchart_at_the_node_limit_is_read() {
        assert_eq!(parse(&nodes(MAX_NODES), Limits::DRAWN).map(|flowchart| flowchart.nodes.len()), Ok(MAX_NODES));
    }

    #[test]
    fn a_flowchart_over_the_node_limit_is_refused() {
        assert_eq!(parse(&nodes(MAX_NODES + 1), Limits::DRAWN), Err(Error::TooManyNodes { nodes: MAX_NODES + 1 }));
    }

    #[test]
    fn subgraphs_count_towards_the_node_limit() {
        let source = format!("{}subgraph s\nend\n", nodes(MAX_NODES));

        assert_eq!(parse(&source, Limits::DRAWN), Err(Error::TooManyNodes { nodes: MAX_NODES + 1 }));
    }

    #[test]
    fn a_flowchart_at_the_edge_limit_is_read() {
        let source = format!("flowchart LR\n{}", "  A --> B\n  A ~~~ B\n".repeat(MAX_EDGES / 2));

        assert_eq!(parse(&source, Limits::DRAWN).map(|flowchart| flowchart.edges.len()), Ok(MAX_EDGES));
    }

    #[test]
    fn invisible_links_count_towards_the_edge_limit() {
        let source = format!("flowchart LR\n  A --> B\n{}", "  A ~~~ B\n".repeat(MAX_EDGES));

        assert_eq!(parse(&source, Limits::DRAWN), Err(Error::TooManyEdges { edges: MAX_EDGES + 1 }));
    }

    #[test]
    fn edges_between_groups_are_counted_before_they_are_made() {
        let group = (0..100).map(|index| format!("n{index}")).collect::<Vec<_>>().join(" & ");
        let source = format!("flowchart LR\n  {group} --> {group}\n");

        assert_eq!(parse(&source, Limits::DRAWN), Err(Error::TooManyEdges { edges: 100 * 100 }));
    }

    #[test]
    fn a_source_over_the_length_limit_is_refused_before_it_is_read() {
        let source = format!("flowchart LR\n{}", " ".repeat(MAX_SOURCE_BYTES));

        assert_eq!(parse(&source, Limits::DRAWN), Err(Error::TooLong { bytes: source.len() }));
    }

    #[test]
    fn a_node_or_a_subgraph_between_two_rows_is_refused_on_a_grid_only() {
        let on = |layout: &str, body: &str| parse(&format!("---\nconfig:\n  layout: {layout}\n---\nflowchart TB\n{body}\n"), Limits::DRAWN);
        let misplaced = |id: &str, coordinate| Err(Invalid::Place { id: id.to_owned(), coordinate }.into());

        assert_eq!(on("grid", "A@{ row: 0.5 }"), misplaced("A", "row"));
        assert_eq!(on("grid", "subgraph S\nA\nend\nS@{ column: null }"), misplaced("S", "column"));
        assert!(on("grid", "A@{ row: 0.5 }\nA@{ row: 1, column: -2 }").is_ok());
        assert!(on("grid", "A e1@--> B\ne1@{ row: 0.5 }").is_ok());
        assert!(on("dagre", "A@{ row: 0.5 }").is_ok());
    }

    #[test]
    fn a_source_without_a_flowchart_header_is_invalid() {
        assert!(matches!(parse("sequenceDiagram\n  A->>B: hi", Limits::DRAWN), Err(Error::Invalid { .. })));
    }
}
