//! Timelines: read as mermaid reads them; not drawn yet, so `render` still calls them unsupported.

mod parse;

#[cfg(fuzzing)]
use crate::error::Error;

/// How much a timeline holds once read.
#[cfg(fuzzing)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Counts {
    /// Sections, periods and events together, as [`MAX_EVENTS`](crate::MAX_EVENTS) counts them.
    pub events: usize,
}

/// Reads `source` within the limits `render` will draw.
#[cfg(fuzzing)]
pub fn counts(source: &str) -> Result<Counts, Error> {
    parse::parse(source, parse::Limits::DRAWN).map(|timeline| Counts { events: timeline.events() })
}
