//! Mindmaps read as mermaid 12.4.1 reads them: its lexer, its grammar and its diagram db, rewritten by hand, so a mindmap
//! means here what it means to mermaid.

#[cfg(test)]
mod agreement;
mod db;
mod grammar;
mod lexer;

use std::fmt;

pub(super) use db::Topic;

use crate::error::{Error, MAX_SOURCE_BYTES, MAX_TOPICS};
use crate::source;
use crate::source::cursor::Unexpected;

/// Longest source, and most topics read before the mindmap is refused.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct Limits {
    pub(super) bytes: usize,
    pub(super) topics: usize,
}

impl Limits {
    /// What `render` draws.
    pub(super) const DRAWN: Self = Self { bytes: MAX_SOURCE_BYTES, topics: MAX_TOPICS };
}

/// Why mermaid would refuse a mindmap; lines are counted as mermaid counts them, once the front matter, directives and
/// comment lines are left out.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum Invalid {
    /// The source does not open with `mindmap`.
    NoDiagram,
    /// No rule of the lexer reads the text at that line.
    Unrecognized { line: usize },
    /// The grammar allows no such token there.
    Unexpected(Unexpected),
    /// A topic is indented no more than the root, where mermaid's db fails.
    SecondRoot { text: String },
    /// An icon or a class comes before any topic, where mermaid's db fails.
    NoTopic,
}

impl fmt::Display for Invalid {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NoDiagram => write!(f, "no diagram type matches the text"),
            Self::Unrecognized { line } => write!(f, "unrecognized text on line {line}"),
            Self::Unexpected(unexpected) => unexpected.fmt(f),
            Self::SecondRoot { text } => write!(f, "a mindmap has one root, and {text:?} is not indented under it"),
            Self::NoTopic => write!(f, "an icon or a class comes before any topic"),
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

/// The topics of the mindmap in `source`, refused as mermaid refuses it or once there are more than `limits` allow.
#[cfg(any(test, fuzzing))]
pub(super) fn parse(source: &str, limits: Limits) -> Result<Vec<Topic>, Error> {
    if source.len() > limits.bytes {
        return Err(Error::TooLong { bytes: source.len() });
    }
    read(&source::prepare(source), limits)
}

/// The topics of the mindmap in `prepared`, refused as mermaid refuses it or once there are more than `limits` allow.
pub(super) fn read(prepared: &source::Prepared, limits: Limits) -> Result<Vec<Topic>, Error> {
    let text = &prepared.text;
    if !source::opens_with(text, "mindmap") {
        return Err(Invalid::NoDiagram.into());
    }
    let statements = grammar::parse(text, &lexer::tokens(text)?)?;
    db::apply(statements, limits)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A mindmap of `count` topics, each under the one before it.
    fn nested(count: usize) -> String {
        format!("mindmap\n{}", (0..count).map(|indent| format!("{}a\n", " ".repeat(indent))).collect::<String>())
    }

    /// A mindmap of `count` topics, all but the first under the first.
    fn siblings(count: usize) -> String {
        format!("mindmap\na\n{}", " b\n".repeat(count - 1))
    }

    #[test]
    fn a_mindmap_at_the_topic_limit_is_read() {
        assert_eq!(parse(&siblings(MAX_TOPICS), Limits::DRAWN).map(|topics| topics.len()), Ok(MAX_TOPICS));
    }

    #[test]
    fn a_mindmap_over_the_topic_limit_is_refused() {
        assert_eq!(parse(&siblings(MAX_TOPICS + 1), Limits::DRAWN), Err(Error::TooManyTopics { topics: MAX_TOPICS + 1 }));
    }

    #[test]
    fn topics_nested_as_deep_as_the_source_limit_allows_are_read() {
        let depth = 350;
        let source = nested(depth);

        let topics = parse(&source, Limits::DRAWN).unwrap();

        assert!(nested(depth + 12).len() > MAX_SOURCE_BYTES, "{}", source.len());
        assert_eq!(topics.iter().map(|topic| topic.parent).collect::<Vec<_>>(), (0..depth).map(|at| at.checked_sub(1)).collect::<Vec<_>>());
    }

    #[test]
    fn a_source_over_the_length_limit_is_refused_before_it_is_read() {
        let source = format!("mindmap\n{}", " ".repeat(MAX_SOURCE_BYTES));

        assert_eq!(parse(&source, Limits::DRAWN), Err(Error::TooLong { bytes: source.len() }));
    }

    #[test]
    fn a_source_without_a_mindmap_header_is_invalid() {
        assert_eq!(parse("flowchart LR\n  A --> B", Limits::DRAWN), Err(Invalid::NoDiagram.into()));
    }
}
