use std::fmt;

/// Longest source [`render`](crate::render) reads, in bytes.
pub const MAX_SOURCE_BYTES: usize = 64 * 1024;
/// Most nodes a flowchart, a state, a class, an ER, a block, an architecture or a requirement diagram may have,
/// as each kind counts them.
pub const MAX_NODES: usize = 200;
/// Most edges a flowchart, a state, a class, an ER, a block, an architecture or a requirement diagram may have:
/// each one is a path search over the whole grid.
pub const MAX_EDGES: usize = 150;
/// Most cells of the grid edges are routed on, margins included.
pub const MAX_AREA: usize = 250_000;
/// Most cells a drawing may cover, width times height: a narrow drawing can be tall.
pub const MAX_CELLS: usize = vt_canvas::MAX_CELLS;
/// Most columns a drawing may take: a wider `max_width` counts as this one.
pub const MAX_WIDTH: u16 = vt_canvas::MAX_WIDTH;
/// Most steps the layout and edge routing of a flowchart, a state, a class, an ER, a block, an architecture or a
/// requirement diagram may take, over every layout tried: a step takes one cell, with the way it is entered from, off a
/// path search's queue, and laying a placement out takes a step for every two cells it covers and one for every 8
/// places and links each pass of its ordering sweeps visits. A gantt chart takes one for each day walked to find the days
/// `excludes` skips.
/// [`Settings::max_steps`](crate::Settings::max_steps) sets fewer.
pub const MAX_STEPS: usize = 6_000_000;
/// Most participants a sequence diagram may have.
pub const MAX_PARTICIPANTS: usize = 50;
/// Most messages a sequence diagram may have, notes, activations and the starts, sections and ends of blocks included.
pub const MAX_MESSAGES: usize = 1_000;
/// Most sections, periods and events a timeline may have together.
pub const MAX_EVENTS: usize = 1_000;
/// Most commits a git graph may make, merges and cherry-picks included.
pub const MAX_COMMITS: usize = 1_000;
/// Most branches a git graph may have, `main` included.
pub const MAX_BRANCHES: usize = 50;
/// Most tasks a gantt chart may have, `vert` markers included, or a journey.
pub const MAX_TASKS: usize = 1_000;
/// Most slices a pie chart may have, a label written again not counted.
pub const MAX_SLICES: usize = 1_000;
/// Most topics a mindmap may have, its root included.
pub const MAX_TOPICS: usize = 1_000;
/// Most columns a block diagram's grid may have, and a block may span: a block one character wide takes 4 columns
/// with its border and the gap to the next, and [`MAX_WIDTH`] holds 250 of those.
pub const MAX_COLUMNS: usize = 250;
/// Most classes a flowchart, a state or a requirement diagram may define with `classDef`, a name defined again counted
/// once.
pub const MAX_CLASSES: usize = 200;
/// Most ids one `classDef`, `class`, `style` or `linkStyle` statement may list: as many as a diagram has nodes.
pub const MAX_STYLED_IDS: usize = MAX_NODES;
/// Most declarations one style may hold, as `fill:#f00,stroke:#0f0` holds two.
pub const MAX_DECLARATIONS: usize = 100;
/// Most classes one node may be given, by `class` or `:::`, a class given twice counted twice.
pub const MAX_NODE_CLASSES: usize = 50;
/// Longest URL a `click` may link a node to, in bytes as the source writes it, once the spaces around it are left out.
pub const MAX_URL_BYTES: usize = vt_canvas::MAX_URL_LENGTH;

// A node links to one URL at most, so a drawing never holds more distinct URLs than a canvas takes.
const _: () = assert!(MAX_NODES <= vt_canvas::MAX_URLS);

/// Why a diagram was not drawn.
///
/// The `String` fields quote the source, which is untrusted: sanitize them before they reach a terminal.
#[non_exhaustive]
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Error {
    /// The source is longer than [`MAX_SOURCE_BYTES`].
    #[non_exhaustive]
    TooLong {
        /// Its length in bytes.
        bytes: usize,
    },
    /// The source is not Mermaid the parser reads.
    #[non_exhaustive]
    Invalid {
        /// The parser's reason, untrusted: it may quote the source.
        reason: String,
    },
    /// The source is a Mermaid diagram of a kind not drawn yet.
    #[non_exhaustive]
    Unsupported {
        /// The word the source opens with, such as `sankey` or `xychart-beta`, untrusted: at most 32 ASCII letters,
        /// digits and `-`.
        kind: String,
    },
    /// The flowchart, state, class, ER, block, architecture or requirement diagram has more than [`MAX_NODES`] nodes.
    #[non_exhaustive]
    TooManyNodes {
        /// Nodes read when reading stopped, at the first over the limit: a lower bound of what the source holds.
        nodes: usize,
    },
    /// The flowchart, state, class, ER, block, architecture or requirement diagram has more than [`MAX_EDGES`] edges.
    #[non_exhaustive]
    TooManyEdges {
        /// Edges read when reading stopped, at the first link over the limit: a lower bound of what the source holds.
        edges: usize,
    },
    /// The sequence diagram has more than [`MAX_PARTICIPANTS`] participants.
    #[non_exhaustive]
    TooManyParticipants {
        /// Participants read when reading stopped, at the first over the limit: a lower bound of what the source holds.
        participants: usize,
    },
    /// The sequence diagram has more than [`MAX_MESSAGES`] messages.
    #[non_exhaustive]
    TooManyMessages {
        /// Messages read when reading stopped, at the first over the limit: a lower bound of what the source holds.
        messages: usize,
    },
    /// The timeline has more than [`MAX_EVENTS`] sections, periods and events.
    #[non_exhaustive]
    TooManyEvents {
        /// Sections, periods and events read when reading stopped, at the first over the limit: a lower bound of what
        /// the source holds.
        events: usize,
    },
    /// The git graph makes more than [`MAX_COMMITS`] commits.
    #[non_exhaustive]
    TooManyCommits {
        /// Commits made when reading stopped, at the first over the limit: a lower bound of what the source makes.
        commits: usize,
    },
    /// The git graph has more than [`MAX_BRANCHES`] branches.
    #[non_exhaustive]
    TooManyBranches {
        /// Branches made when reading stopped, at the first over the limit: a lower bound of what the source makes.
        branches: usize,
    },
    /// The gantt chart or the journey has more than [`MAX_TASKS`] tasks.
    #[non_exhaustive]
    TooManyTasks {
        /// Tasks read when reading stopped, at the first over the limit: a lower bound of what the source holds.
        tasks: usize,
    },
    /// The pie chart has more than [`MAX_SLICES`] slices.
    #[non_exhaustive]
    TooManySlices {
        /// Slices read when reading stopped, at the first over the limit: a lower bound of what the source holds.
        slices: usize,
    },
    /// The mindmap has more than [`MAX_TOPICS`] topics.
    #[non_exhaustive]
    TooManyTopics {
        /// Topics read when reading stopped, at the first over the limit: a lower bound of what the source holds.
        topics: usize,
    },
    /// The block diagram has a grid of more than [`MAX_COLUMNS`] columns, or a block spanning more.
    #[non_exhaustive]
    TooManyColumns {
        /// The columns written, or [`usize::MAX`] for a number past it.
        columns: usize,
    },
    /// The flowchart, state, class, ER, requirement or block diagram defines more than [`MAX_CLASSES`] classes.
    #[non_exhaustive]
    TooManyClasses {
        /// Classes read when reading stopped, at the first over the limit.
        classes: usize,
    },
    /// A `classDef`, `class`, `style` or `linkStyle` statement lists more than [`MAX_STYLED_IDS`] ids.
    #[non_exhaustive]
    TooManyStyledIds {
        /// The ids the statement lists.
        ids: usize,
    },
    /// A style holds more than [`MAX_DECLARATIONS`] declarations.
    #[non_exhaustive]
    TooManyDeclarations {
        /// Declarations read when reading stopped, at the first over the limit.
        declarations: usize,
    },
    /// A node is given more than [`MAX_NODE_CLASSES`] classes.
    #[non_exhaustive]
    TooManyNodeClasses {
        /// Classes given when reading stopped, at the first over the limit.
        classes: usize,
    },
    /// A `click` links a node to a URL longer than [`MAX_URL_BYTES`] as the source writes it.
    #[non_exhaustive]
    UrlTooLong {
        /// Its length in bytes.
        bytes: usize,
    },
    /// The drawing would cover more cells than a limit allows: [`MAX_AREA`] on a graph's routing grid, [`MAX_CELLS`]
    /// on the canvas.
    #[non_exhaustive]
    TooLarge {
        /// Its columns.
        width: usize,
        /// Its rows.
        height: usize,
        /// The limit it is over.
        max_cells: usize,
    },
    /// No layout fits the columns the caller allows: it may draw again wider, or show the source.
    #[non_exhaustive]
    TooWide {
        /// Columns the narrowest layout found needs.
        width: usize,
        /// Columns allowed.
        max_width: usize,
    },
    /// Laying the diagram out and routing its edges, or walking the days a gantt chart excludes, took more steps than
    /// [`Settings::max_steps`](crate::Settings::max_steps) allows, [`MAX_STEPS`] at most, over every layout tried.
    TooComplex,
    /// No path on the grid joins two nodes without crossing a third.
    #[non_exhaustive]
    Unroutable {
        /// The id of the node the edge leaves, untrusted: it quotes the source.
        from: String,
        /// The id of the node it points to, untrusted: it quotes the source.
        to: String,
    },
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::TooLong { bytes } => write!(f, "the diagram is {bytes} bytes, over the {MAX_SOURCE_BYTES} byte limit"),
            Self::Invalid { reason } => write!(f, "the diagram does not parse: {reason}"),
            Self::Unsupported { kind } => write!(f, "{kind} diagrams are not drawn as text yet"),
            Self::TooManyNodes { nodes } => write!(f, "the diagram has over {MAX_NODES} nodes: reading stopped at {nodes}"),
            Self::TooManyEdges { edges } => write!(f, "the diagram has over {MAX_EDGES} edges: reading stopped at {edges}"),
            Self::TooManyParticipants { participants } => {
                write!(f, "the sequence diagram has over {MAX_PARTICIPANTS} participants: reading stopped at {participants}")
            }
            Self::TooManyMessages { messages } => {
                write!(f, "the sequence diagram has over {MAX_MESSAGES} messages: reading stopped at {messages}")
            }
            Self::TooManyEvents { events } => {
                write!(f, "the timeline has over {MAX_EVENTS} sections, periods and events: reading stopped at {events}")
            }
            Self::TooManyCommits { commits } => write!(f, "the git graph makes over {MAX_COMMITS} commits: reading stopped at {commits}"),
            Self::TooManyBranches { branches } => {
                write!(f, "the git graph has over {MAX_BRANCHES} branches: reading stopped at {branches}")
            }
            Self::TooManyTasks { tasks } => write!(f, "the diagram has over {MAX_TASKS} tasks: reading stopped at {tasks}"),
            Self::TooManySlices { slices } => write!(f, "the pie chart has over {MAX_SLICES} slices: reading stopped at {slices}"),
            Self::TooManyTopics { topics } => write!(f, "the mindmap has over {MAX_TOPICS} topics: reading stopped at {topics}"),
            Self::TooManyColumns { columns } => {
                write!(f, "the block diagram asks for {columns} columns, over the {MAX_COLUMNS} column limit")
            }
            Self::TooManyClasses { classes } => write!(f, "the diagram defines over {MAX_CLASSES} classes: reading stopped at {classes}"),
            Self::TooManyStyledIds { ids } => write!(f, "a styling statement lists {ids} ids, over the {MAX_STYLED_IDS} id limit"),
            Self::TooManyDeclarations { declarations } => {
                write!(f, "a style holds over {MAX_DECLARATIONS} declarations: reading stopped at {declarations}")
            }
            Self::TooManyNodeClasses { classes } => {
                write!(f, "a node is given over {MAX_NODE_CLASSES} classes: reading stopped at {classes}")
            }
            Self::UrlTooLong { bytes } => write!(f, "a link's URL is {bytes} bytes, over the {MAX_URL_BYTES} byte limit"),
            Self::TooLarge { width, height, max_cells } => write!(f, "a {width}x{height} drawing is over the {max_cells} cell limit"),
            Self::TooWide { width, max_width } => write!(f, "the drawing needs {width} columns, more than the {max_width} allowed"),
            Self::TooComplex => write!(f, "drawing the diagram takes more steps than allowed"),
            Self::Unroutable { from, to } => write!(f, "no path joins {from} to {to}"),
        }
    }
}

impl Error {
    /// Whether the diagram is over a bound on its size or on the work drawing it takes, rather than unreadable, not
    /// drawn yet, too wide for the caller or without a path.
    pub const fn is_limit(&self) -> bool {
        match self {
            Self::TooLong { .. }
            | Self::TooManyNodes { .. }
            | Self::TooManyEdges { .. }
            | Self::TooManyParticipants { .. }
            | Self::TooManyMessages { .. }
            | Self::TooManyEvents { .. }
            | Self::TooManyCommits { .. }
            | Self::TooManyBranches { .. }
            | Self::TooManyTasks { .. }
            | Self::TooManySlices { .. }
            | Self::TooManyTopics { .. }
            | Self::TooManyColumns { .. }
            | Self::TooManyClasses { .. }
            | Self::TooManyStyledIds { .. }
            | Self::TooManyDeclarations { .. }
            | Self::TooManyNodeClasses { .. }
            | Self::UrlTooLong { .. }
            | Self::TooLarge { .. }
            | Self::TooComplex => true,
            Self::Invalid { .. } | Self::Unsupported { .. } | Self::TooWide { .. } | Self::Unroutable { .. } => false,
        }
    }
}

impl std::error::Error for Error {}

/// The first of `tries` that is not too wide for `max_width`, or too wide with the narrowest width tried; the tries
/// after it are never made.
pub(crate) fn first_fitting<T>(tries: impl IntoIterator<Item = Result<T, Error>>, max_width: u16) -> Result<T, Error> {
    let mut narrowest = usize::MAX;
    for tried in tries {
        match tried {
            Err(Error::TooWide { width, .. }) => narrowest = narrowest.min(width),
            done => return done,
        }
    }
    Err(Error::TooWide { width: narrowest, max_width: usize::from(max_width) })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn errors_over_a_bound_are_limits() {
        let limits = [
            Error::TooLong { bytes: MAX_SOURCE_BYTES + 1 },
            Error::TooManyNodes { nodes: MAX_NODES + 1 },
            Error::TooManyEdges { edges: MAX_EDGES + 1 },
            Error::TooManyParticipants { participants: MAX_PARTICIPANTS + 1 },
            Error::TooManyMessages { messages: MAX_MESSAGES + 1 },
            Error::TooManyEvents { events: MAX_EVENTS + 1 },
            Error::TooManyCommits { commits: MAX_COMMITS + 1 },
            Error::TooManyBranches { branches: MAX_BRANCHES + 1 },
            Error::TooManyTasks { tasks: MAX_TASKS + 1 },
            Error::TooManySlices { slices: MAX_SLICES + 1 },
            Error::TooManyTopics { topics: MAX_TOPICS + 1 },
            Error::TooManyColumns { columns: MAX_COLUMNS + 1 },
            Error::TooManyClasses { classes: MAX_CLASSES + 1 },
            Error::TooManyStyledIds { ids: MAX_STYLED_IDS + 1 },
            Error::TooManyDeclarations { declarations: MAX_DECLARATIONS + 1 },
            Error::TooManyNodeClasses { classes: MAX_NODE_CLASSES + 1 },
            Error::UrlTooLong { bytes: MAX_URL_BYTES + 1 },
            Error::TooLarge { width: MAX_AREA, height: 2, max_cells: MAX_AREA },
            Error::TooComplex,
        ];

        assert!(limits.iter().all(Error::is_limit));
    }

    #[test]
    fn errors_about_the_source_the_width_or_a_path_are_not_limits() {
        let others = [
            Error::Invalid { reason: String::new() },
            Error::Unsupported { kind: "sankey".to_owned() },
            Error::TooWide { width: 81, max_width: 80 },
            Error::Unroutable { from: "a".to_owned(), to: "b".to_owned() },
        ];

        assert!(!others.iter().any(Error::is_limit));
    }

    fn too_wide(width: usize) -> Result<u8, Error> {
        Err(Error::TooWide { width, max_width: 10 })
    }

    #[test]
    fn the_first_try_that_fits_is_kept_and_none_after_it_is_made() {
        let tries = [too_wide(12), Ok(1), Err(Error::TooComplex)];

        assert_eq!(first_fitting(tries, 10), Ok(1));
        assert_eq!(first_fitting([too_wide(12), Err(Error::TooComplex), Ok(1)], 10), Err(Error::TooComplex));
    }

    #[test]
    fn tries_all_too_wide_are_too_wide_with_the_narrowest_width_tried() {
        assert_eq!(first_fitting([too_wide(14), too_wide(12), too_wide(13)], 10), too_wide(12));
    }
}
