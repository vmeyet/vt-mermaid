//! Block diagrams read as mermaid 12.3.0 reads them: its lexer, its grammar and its diagram db, rewritten by hand, so
//! a block diagram means here what it means to mermaid.

#[cfg(test)]
mod agreement;
mod db;
mod grammar;
mod lexer;

use std::fmt;

pub(super) use db::{Block, BlockDiagram, Edge, Head, Shape, Stroke};
pub(super) use lexer::Direction;

use crate::error::{Error, MAX_COLUMNS, MAX_EDGES, MAX_NODES, MAX_SOURCE_BYTES};
use crate::source;
use crate::source::cursor::Unexpected;

/// How much a block diagram may hold.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct Limits {
    pub(super) bytes: usize,
    /// Blocks: each named one, each composite and each column of a `space`.
    pub(super) nodes: usize,
    pub(super) edges: usize,
    /// Columns of a grid, and columns a block spans.
    pub(super) columns: usize,
}

impl Limits {
    /// What `render` reads.
    pub(super) const DRAWN: Self = Self { bytes: MAX_SOURCE_BYTES, nodes: MAX_NODES, edges: MAX_EDGES, columns: MAX_COLUMNS };
}

/// Why mermaid would refuse a block diagram; lines are counted as mermaid counts them, once the front matter,
/// directives and comment lines are left out.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum Invalid {
    /// The source does not open with `block`.
    NoDiagram,
    /// No rule of the lexer reads the text at that line.
    Unrecognized { line: usize },
    /// The grammar allows no such token there.
    Unexpected { line: usize, found: String },
    /// A `style` names no block made before it, which mermaid's db fails on.
    Unstyled { id: String },
}

impl fmt::Display for Invalid {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NoDiagram => write!(f, "no diagram type matches the text"),
            Self::Unrecognized { line } => write!(f, "unrecognized text on line {line}"),
            Self::Unexpected { line, found } => write!(f, "unexpected {found} on line {line}"),
            Self::Unstyled { id } => write!(f, "no block {id:?} to style"),
        }
    }
}

impl From<Unexpected> for Invalid {
    fn from(Unexpected { line, found }: Unexpected) -> Self {
        Self::Unexpected { line, found }
    }
}

impl From<Invalid> for Error {
    fn from(invalid: Invalid) -> Self {
        Self::Invalid { reason: invalid.to_string() }
    }
}

/// The block diagram in `source`, refused as mermaid refuses it or once it holds more than `limits` allow.
#[cfg(any(test, fuzzing))]
pub(super) fn parse(source: &str, limits: Limits) -> Result<BlockDiagram, Error> {
    if source.len() > limits.bytes {
        return Err(Error::TooLong { bytes: source.len() });
    }
    read(&source::prepare(source), limits)
}

/// The diagram in `prepared`, refused as mermaid refuses it or once it holds more than `limits` allow.
pub(super) fn read(prepared: &source::Prepared, limits: Limits) -> Result<BlockDiagram, Error> {
    let text = &prepared.text;
    if !source::opens_with(text, "block") {
        return Err(Invalid::NoDiagram.into());
    }
    let tokens = lexer::tokens(text)?;
    db::apply(grammar::parse(text, &tokens)?, limits)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn blocks(count: usize) -> String {
        format!("block\n{}", (0..count).map(|index| format!("  b{index}\n")).collect::<String>())
    }

    fn edges(count: usize) -> String {
        format!("block\n{}", "  a --> b\n".repeat(count))
    }

    fn nested(depth: usize) -> String {
        format!("block\n{}  a\n{}", "  block\n".repeat(depth), "  end\n".repeat(depth))
    }

    #[test]
    fn a_diagram_at_the_block_limit_is_read() {
        assert_eq!(parse(&blocks(MAX_NODES), Limits::DRAWN).map(|diagram| diagram.blocks.len()), Ok(MAX_NODES));
    }

    #[test]
    fn a_diagram_over_the_block_limit_is_refused() {
        assert_eq!(parse(&blocks(MAX_NODES + 1), Limits::DRAWN), Err(Error::TooManyNodes { nodes: MAX_NODES + 1 }));
    }

    #[test]
    fn each_column_of_a_space_counts_towards_the_block_limit() {
        let at_the_limit = format!("block\n  space:{MAX_NODES}\n");
        let over = format!("block\n  a space:{}\n", usize::MAX);

        assert_eq!(parse(&at_the_limit, Limits::DRAWN).map(|diagram| diagram.blocks.len()), Ok(MAX_NODES));
        assert_eq!(parse(&over, Limits::DRAWN), Err(Error::TooManyNodes { nodes: usize::MAX }));
    }

    #[test]
    fn composites_nested_to_the_block_limit_are_read_and_one_more_is_refused() {
        assert!(parse(&nested(MAX_NODES - 1), Limits::DRAWN).is_ok());
        assert_eq!(parse(&nested(MAX_NODES), Limits::DRAWN), Err(Error::TooManyNodes { nodes: MAX_NODES + 1 }));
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
    fn columns_and_widths_at_the_column_limit_are_read() {
        let source = format!("block\n  columns {MAX_COLUMNS}\n  a:{MAX_COLUMNS}\n");

        assert_eq!(
            parse(&source, Limits::DRAWN).map(|diagram| (diagram.columns, diagram.blocks[0].width)),
            Ok((Some(MAX_COLUMNS), MAX_COLUMNS))
        );
    }

    #[test]
    fn columns_or_a_width_over_the_column_limit_are_refused() {
        let over = MAX_COLUMNS + 1;

        assert_eq!(parse(&format!("block\n  columns {over}\n  a\n"), Limits::DRAWN), Err(Error::TooManyColumns { columns: over }));
        assert_eq!(parse(&format!("block\n  block:g:{over}\n    a\n  end\n"), Limits::DRAWN), Err(Error::TooManyColumns { columns: over }));
    }

    #[test]
    fn a_source_over_the_length_limit_is_refused_before_it_is_read() {
        let source = format!("block\n{}", " ".repeat(MAX_SOURCE_BYTES));

        assert_eq!(parse(&source, Limits::DRAWN), Err(Error::TooLong { bytes: source.len() }));
    }

    #[test]
    fn a_source_without_a_block_header_is_invalid() {
        assert!(matches!(parse("flowchart LR\n  A --> B", Limits::DRAWN), Err(Error::Invalid { .. })));
    }
}
