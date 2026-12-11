//! Git graphs: read as mermaid reads them; not drawn yet, so `render` still calls them unsupported.

mod parse;

#[cfg(fuzzing)]
use crate::error::Error;

/// How much a git graph holds once read.
#[cfg(fuzzing)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Counts {
    /// Commits kept, at most [`MAX_COMMITS`](crate::MAX_COMMITS).
    pub commits: usize,
    /// Branches, `main` included, at most [`MAX_BRANCHES`](crate::MAX_BRANCHES).
    pub branches: usize,
}

/// Reads `source` within the limits `render` will draw.
#[cfg(fuzzing)]
pub fn counts(source: &str) -> Result<Counts, Error> {
    parse::parse(source, parse::Limits::DRAWN).map(|graph| Counts { commits: graph.commits.len(), branches: graph.branches.len() })
}
