//! Git graphs read as mermaid 12.3.0 reads them: its lexer, its grammar and its diagram db, rewritten by hand, so a
//! git graph means here what it means to mermaid.

#[cfg(test)]
mod agreement;
mod db;
mod grammar;
mod lexer;

use std::fmt;

pub(super) use db::{Commit, CommitType, Direction, GitGraph};

use crate::error::{Error, MAX_BRANCHES, MAX_COMMITS, MAX_SOURCE_BYTES};
use crate::source;
use crate::source::lexer::langium::Unexpected;

/// Longest source, and most commits and branches made before the git graph is refused.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct Limits {
    pub(super) bytes: usize,
    pub(super) commits: usize,
    pub(super) branches: usize,
}

impl Limits {
    /// What `render` draws.
    pub(super) const DRAWN: Self = Self { bytes: MAX_SOURCE_BYTES, commits: MAX_COMMITS, branches: MAX_BRANCHES };
}

/// Why mermaid would refuse a git graph; lines are counted as mermaid counts them, once the front matter, directives
/// and comment lines are left out.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum Invalid {
    /// The source does not open with `gitGraph`.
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
    BranchExists {
        branch: String,
    },
    UnknownBranch {
        branch: String,
    },
    /// A merge of the branch checked out, or of the branch its head commit was made on.
    MergeItself {
        branch: String,
    },
    EmptyBranch {
        branch: String,
    },
    SameHead {
        branch: String,
    },
    IdTaken {
        id: String,
    },
    /// A cherry-pick names no commit, or one that is not there.
    UnknownCommit {
        id: Option<String>,
    },
    NotAParent {
        parent: String,
    },
    /// A cherry-picked merge needs the parent it is taken from.
    MergeWithoutParent {
        id: String,
    },
    AlreadyOnBranch {
        id: String,
    },
}

impl fmt::Display for Invalid {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NoDiagram => write!(f, "no diagram type matches the text"),
            Self::Unrecognized { line } => write!(f, "unrecognized text on line {line}"),
            Self::Unexpected { line, found } => write!(f, "unexpected {found} on line {line}"),
            Self::BranchExists { branch } => write!(f, "the branch {branch:?} exists already"),
            Self::UnknownBranch { branch } => write!(f, "no branch {branch:?}"),
            Self::MergeItself { branch } => write!(f, "the branch {branch:?} is merged into itself"),
            Self::EmptyBranch { branch } => write!(f, "the branch {branch:?} has no commits"),
            Self::SameHead { branch } => write!(f, "the branch {branch:?} has the same head as the branch checked out"),
            Self::IdTaken { id } => write!(f, "the id {id:?} is already in use"),
            Self::UnknownCommit { id: Some(id) } => write!(f, "no commit {id:?} to cherry-pick"),
            Self::UnknownCommit { id: None } => write!(f, "a cherry-pick names no commit"),
            Self::NotAParent { parent } => write!(f, "{parent:?} is not a parent of the cherry-picked commit"),
            Self::MergeWithoutParent { id } => write!(f, "the merge {id:?} is cherry-picked without naming a parent"),
            Self::AlreadyOnBranch { id } => write!(f, "the commit {id:?} is already on the branch checked out"),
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

/// The git graph in `source`, refused as mermaid refuses it or once it makes more than `limits` allow.
#[cfg(any(test, fuzzing))]
pub(super) fn parse(source: &str, limits: Limits) -> Result<GitGraph, Error> {
    if source.len() > limits.bytes {
        return Err(Error::TooLong { bytes: source.len() });
    }
    read(&source::prepare(source), limits)
}

/// The git graph in `prepared`, refused as mermaid refuses it or once it makes more than `limits` allow.
pub(super) fn read(prepared: &source::Prepared, limits: Limits) -> Result<GitGraph, Error> {
    let text = &prepared.text;
    if !source::opens_with(text, "gitGraph") {
        return Err(Invalid::NoDiagram.into());
    }
    let statements = grammar::parse(text, &lexer::tokens(text)?)?;
    db::apply(statements, db::MainBranch::read(&prepared.config), limits)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A git graph of `commits` commits on `main`.
    fn commits(commits: usize) -> String {
        format!("gitGraph\n{}", "  commit\n".repeat(commits))
    }

    /// A git graph of `branches` branches, `main` included.
    fn branches(branches: usize) -> String {
        format!("gitGraph\n{}", (1..branches).map(|index| format!("  branch b{index}\n")).collect::<String>())
    }

    #[test]
    fn a_git_graph_at_the_commit_limit_is_read() {
        assert_eq!(parse(&commits(MAX_COMMITS), Limits::DRAWN).map(|graph| graph.commits.len()), Ok(MAX_COMMITS));
    }

    #[test]
    fn a_git_graph_over_the_commit_limit_is_refused() {
        assert_eq!(parse(&commits(MAX_COMMITS + 1), Limits::DRAWN), Err(Error::TooManyCommits { commits: MAX_COMMITS + 1 }));
    }

    #[test]
    fn a_git_graph_at_the_branch_limit_is_read() {
        assert_eq!(parse(&branches(MAX_BRANCHES), Limits::DRAWN).map(|graph| graph.branches.len()), Ok(MAX_BRANCHES));
    }

    #[test]
    fn a_git_graph_over_the_branch_limit_is_refused() {
        assert_eq!(parse(&branches(MAX_BRANCHES + 1), Limits::DRAWN), Err(Error::TooManyBranches { branches: MAX_BRANCHES + 1 }));
    }

    #[test]
    fn a_source_over_the_length_limit_is_refused_before_it_is_read() {
        let source = format!("gitGraph\n{}", " ".repeat(MAX_SOURCE_BYTES));

        assert_eq!(parse(&source, Limits::DRAWN), Err(Error::TooLong { bytes: source.len() }));
    }

    #[test]
    fn a_source_without_a_git_graph_header_is_invalid() {
        assert_eq!(parse("flowchart LR\n  A --> B", Limits::DRAWN), Err(Invalid::NoDiagram.into()));
    }
}
