//! Gantt charts: read as mermaid reads them, their dates worked out; not drawn yet, so `render` still calls them
//! unsupported.

#[cfg(test)]
mod axis;
mod parse;
mod time;

#[cfg(fuzzing)]
use crate::error::Error;

/// How much a gantt chart holds once read.
#[cfg(fuzzing)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Counts {
    /// Tasks read, at most [`MAX_TASKS`](crate::MAX_TASKS).
    pub tasks: usize,
}

/// Reads `source` within the limits `render` will draw.
#[cfg(fuzzing)]
pub fn counts(source: &str) -> Result<Counts, Error> {
    parse::parse(source, parse::Limits::DRAWN).map(|gantt| Counts { tasks: gantt.tasks.len() })
}
