//! Mermaid diagrams drawn as text on a vt-canvas grid.
//!
//! ```
//! let canvas = vt_mermaid::render("flowchart LR\n  A --> B", 80)?;
//! let lines: Vec<String> = canvas.lines(vt_mermaid::GlyphSet::Unicode).collect();
//! assert_eq!(lines.len(), 3);
//! # Ok::<(), vt_mermaid::Error>(())
//! ```
//!
//! [`render`] takes the defaults, [`render_with`] takes [`Settings`].
//! A row of the drawing is [`Run`]s of text, each with its [`Role`] and the colours the source sets, for the caller to
//! map to a palette.
//!
//! # Untrusted input
//!
//! Mermaid source is untrusted, so every size has a limit, checked before the work starts.
//! Going over one is an [`Error`] the caller can match, for which [`Error::is_limit`] is true, never a panic.
//! The same source at the same settings gives the same drawing or the same error on every machine.
//!
//! The crate never prints, and never reads files, the environment or the clock.
//! What is left to the caller:
//!
//! - The text of a drawing, [`Error::Invalid`]'s reason, [`Error::Unsupported`]'s kind and the ids of
//!   [`Error::Unroutable`] come from the source: clean them for the terminal before printing them.
//! - [`Run::url`] holds no control character, so it cannot break out of the OSC 8 escape it is written in, but it is
//!   still the source's URL: check its scheme before opening it.
//!   A URL running a script (`javascript:`, `data:`, `vbscript:`) links nothing, and a `click` running a callback is
//!   ignored, as in mermaid.
//! - A diagram that takes all of [`MAX_STEPS`] can hold a call for about a second: a host that cannot wait sets fewer
//!   with [`Settings::max_steps`].

#[cfg(test)]
mod agreement;
mod architecture;
#[cfg(test)]
mod bar;
mod block;
mod cell;
mod class;
mod er;
mod error;
mod flowchart;
mod gantt;
mod git;
mod graph;
mod journey;
mod kind;
mod label;
mod markup;
mod mindmap;
mod outline;
mod paint;
#[cfg(any(test, fuzzing))]
mod pie;
mod requirement;
mod role;
mod sequence;
mod settings;
mod source;
mod state;
mod style;
mod timeline;
mod title;

pub use error::{
    Error, MAX_AREA, MAX_BRANCHES, MAX_CELLS, MAX_CLASSES, MAX_COLUMNS, MAX_COMMITS, MAX_DECLARATIONS, MAX_EDGES, MAX_EVENTS, MAX_MESSAGES,
    MAX_NODE_CLASSES, MAX_NODES, MAX_PARTICIPANTS, MAX_SLICES, MAX_SOURCE_BYTES, MAX_STEPS, MAX_STYLED_IDS, MAX_TASKS, MAX_TOPICS,
    MAX_URL_BYTES, MAX_WIDTH,
};
use kind::Kind;
pub use paint::{Paint, Rgb};
pub use role::Role;
pub use settings::{LongWords, Settings, Styles};
pub use vt_canvas::{Canvas, Emphasis, GlyphSet, Run};

/// Exact measures of a drawing, for the scoreboard: unstable and not part of the API, behind the `measure` feature.
#[cfg(feature = "measure")]
#[doc(hidden)]
pub use graph::measure::Measures;

/// Reads a diagram as `render` does, without laying it out, for the fuzzer: built only with `--cfg fuzzing`, as
/// cargo-fuzz builds.
#[cfg(fuzzing)]
#[doc(hidden)]
pub use {
    architecture::counts as read_architecture,
    block::counts as read_block,
    class::counts as read_class,
    er::counts as read_er,
    flowchart::counts as read_flowchart,
    gantt::{Counts as GanttCounts, counts as read_gantt},
    git::{Counts as GitCounts, counts as read_git},
    graph::Counts as GraphCounts,
    journey::{Counts as JourneyCounts, counts as read_journey},
    mindmap::{Counts as MindmapCounts, counts as read_mindmap},
    pie::{Counts as PieCounts, counts as read_pie},
    requirement::counts as read_requirement,
    sequence::{Counts as SequenceCounts, counts as read_sequence},
    state::counts as read_state,
    timeline::{Counts as TimelineCounts, counts as read_timeline},
};

/// Draws a diagram of a graph kind as [`render`] does, then measures the drawing: unstable and not part of the API,
/// behind the `measure` feature.
#[cfg(feature = "measure")]
#[doc(hidden)]
pub fn measure(source: &str, max_width: u16) -> Result<Measures, Error> {
    let prepared = source::prepared(source)?;
    match Kind::of(&prepared)? {
        Kind::Graph(read) | Kind::Untitled(read) => graph::measured(&read(&prepared, Styles::Drawn)?, max_width),
        Kind::Placed(read) => graph::measured_placed(&read(&prepared, Styles::Drawn)?, max_width),
        Kind::Own(_) => Err(Error::Unsupported { kind: source::header(&prepared.text) }),
    }
}

/// Draws the diagram in `source` no wider than `max_width` columns, and never more than [`MAX_WIDTH`].
///
/// A node a `click` links to a URL has it as the [`Run::url`] of every cell of its rectangle, so the caller may write
/// it as an OSC 8 hyperlink.
/// The URL is untrusted but holds no control character, so it cannot end the escape it is written in; a URL mermaid
/// blanks as running a script (`javascript:`, `data:`, `vbscript:`) links nothing.
///
/// ```
/// let canvas = vt_mermaid::render("flowchart LR\n  A\n  click A \"https://example.com\"", 80)?;
/// let linked = canvas.rows(vt_mermaid::GlyphSet::Unicode).flatten().filter(|run| run.url.as_deref() == Some("https://example.com"));
/// assert_eq!(linked.map(|run| run.text).collect::<String>(), "┌───┐│ A │└───┘");
/// # Ok::<(), vt_mermaid::Error>(())
/// ```
pub fn render(source: &str, max_width: u16) -> Result<Canvas<Paint>, Error> {
    render_with(source, Settings::new(max_width))
}

/// Draws the diagram in `source` as `settings` say.
///
/// ```
/// use vt_mermaid::{LongWords, Settings};
///
/// let settings = Settings::new(80).long_words(LongWords::Cut);
/// let canvas = vt_mermaid::render_with("flowchart LR\n  A[a-word-far-too-long-to-stand-on-one-line-of-a-node]", settings)?;
/// assert_eq!(canvas.rows(vt_mermaid::GlyphSet::Unicode).count(), 3);
/// # Ok::<(), vt_mermaid::Error>(())
/// ```
pub fn render_with(source: &str, settings: Settings) -> Result<Canvas<Paint>, Error> {
    let prepared = source::prepared(source)?;
    Kind::of(&prepared)?.render(&prepared, settings.clamped())
}

/// The README's examples, run as doc tests.
#[cfg(doctest)]
#[doc = include_str!("../README.md")]
struct ReadmeExamples;

#[cfg(test)]
mod tests {
    use super::*;

    fn lines(drawn: Result<Canvas<Paint>, Error>) -> Result<Vec<String>, Error> {
        drawn.map(|canvas| canvas.lines(GlyphSet::Unicode).collect())
    }

    /// A chain of 60 nodes flowing sideways needs more than [`MAX_WIDTH`] columns as written.
    fn long_chain() -> String {
        format!("flowchart LR\n{}", (1..60).map(|index| format!("  n{} --> n{index}\n", index - 1)).collect::<String>())
    }

    #[test]
    fn a_flowchart_with_nothing_after_its_header_is_an_empty_canvas() {
        assert_eq!(lines(render("graph", 80)), Ok(Vec::new()));
    }

    #[test]
    fn a_width_over_the_canvas_limit_draws_as_the_limit_does() {
        let at_the_limit = lines(render(&long_chain(), MAX_WIDTH));

        assert!(at_the_limit.is_ok(), "{at_the_limit:?}");
        assert_eq!(lines(render(&long_chain(), MAX_WIDTH + 1)), at_the_limit);
        assert_eq!(lines(render(&long_chain(), u16::MAX)), at_the_limit);
    }

    #[test]
    fn a_width_over_the_canvas_limit_set_on_the_settings_draws_as_the_limit_does() {
        let mut settings = Settings::new(MAX_WIDTH);
        settings.max_width = u16::MAX;

        assert_eq!(lines(render_with(&long_chain(), settings)), lines(render(&long_chain(), MAX_WIDTH)));
    }

    #[test]
    fn composite_states_nested_to_the_node_limit_are_too_large_to_route() {
        let opened: String = (0..MAX_NODES - 1).map(|index| format!("  state c{index} {{\n")).collect();
        let source = format!("stateDiagram-v2\n{opened}  deep\n{}", "  }\n".repeat(MAX_NODES - 1));

        assert!(matches!(render(&source, MAX_WIDTH), Err(Error::TooLarge { max_cells: MAX_AREA, .. })));
    }

    /// Found by fuzzing: subgraphs named alike around a relationship repeated between two entities leave it no path
    /// whatever the placement, which the ladder stops trying once the same edge is stuck twice.
    #[test]
    fn an_edge_walled_in_whatever_the_placement_is_unroutable() {
        let source = include_str!("../benches/inputs/fuzzed-er.mmd");

        assert_eq!(render(source, 200), Err(Error::Unroutable { from: "I1".to_owned(), to: "F1".to_owned() }));
    }

    #[test]
    fn a_kind_mermaid_knows_but_not_drawn_is_unsupported_and_names_its_header() {
        let refused = render("xychart-beta\n  bar [1, 2]", 80);

        assert_eq!(refused, Err(Error::Unsupported { kind: "xychart-beta".to_owned() }));
        assert_eq!(refused.unwrap_err().to_string(), "xychart-beta diagrams are not drawn as text yet");
    }
}
