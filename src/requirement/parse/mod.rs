//! Requirement diagrams read as mermaid 12.3.0 reads them: its lexer, rewritten by hand, so a token means here what it
//! means to mermaid.

mod lexer;

/// Why mermaid would refuse a requirement diagram; lines are counted as mermaid counts them, once the front matter,
/// directives and comment lines are left out.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum Invalid {
    /// No rule of the lexer reads the text at that line.
    Unrecognized { line: usize },
}
