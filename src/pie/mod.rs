//! Pie charts, read as mermaid reads them and laid out; not drawn yet.

#[cfg(test)]
mod diagram;
#[cfg(test)]
mod layout;
mod parse;

#[cfg(fuzzing)]
use crate::error::Error;

/// How much a pie chart holds once read.
#[cfg(fuzzing)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Counts {
    /// Slices read, at most [`MAX_SLICES`](crate::MAX_SLICES).
    pub slices: usize,
}

/// Reads `source` within the limits `render` draws.
#[cfg(fuzzing)]
pub fn counts(source: &str) -> Result<Counts, Error> {
    parse::parse(source, parse::Limits::DRAWN).map(|pie| Counts { slices: pie.slices.len() })
}
