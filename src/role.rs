/// What a cell of a diagram is drawn for; the caller maps each role to a colour.
#[non_exhaustive]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum Role {
    /// Empty cells and anything without a role of its own.
    #[default]
    Plain,
    /// The border of a node, a participant's box or figure, a gantt chart's bar.
    Node,
    /// A line between nodes, a lifeline or a message, and its tips.
    Edge,
    /// Text: a node's name, an edge's label, a message.
    Label,
    /// The frame around a group of nodes, a sequence block, a note, and its title.
    Group,
    /// Text inside `<code>` in a label, with the emphasis the label's markup sets.
    Code,
    /// A line behind a chart that only helps reading its axis, such as a gantt chart's date lines, to draw fainter than
    /// an [`Edge`](Self::Edge); a caller without a fainter colour draws it as one.
    Grid,
    /// A gantt chart's bar for a task done.
    Done,
    /// A gantt chart's bar for a task under way.
    Active,
    /// A gantt chart's bar for a critical task, whatever else it is.
    Critical,
    /// One of several parts a diagram tells apart by number: a git graph's branch, with its line, its commits and its
    /// name; a branch of a mindmap, with its lines and the name it starts with; a section of a timeline, with its title and
    /// its periods' boxes or its axis; a section's name or an actor of a user
    /// journey; or a pie chart's slice, with its bar.
    ///
    /// Numbered from 0 in the order drawn, and always under [`Role::MAX_SERIES`]: past the number of colours mermaid
    /// has for the kind, 8 in a git graph, 11 in a mindmap, 12 in a timeline or a pie chart and 7 for a journey's sections, it starts over.
    /// A journey's actors, 6 numbers, follow its sections' numbers, so that a section and an actor differ while the caller has colours left.
    /// A caller with fewer colours takes the number modulo its own; one with none for it draws it as [`Label`](Self::Label),
    /// since it holds names as well as lines, and nothing is told by its colour alone.
    Series(u8),
}

impl Role {
    /// How many numbers [`Role::Series`] takes at most, whatever the kind.
    pub const MAX_SERIES: u8 = 12;

    /// The series at `index`, starting over after `colours`, the number mermaid's theme has for the kind.
    pub(crate) fn series(index: usize, colours: u8) -> Self {
        let colours = colours.clamp(1, Self::MAX_SERIES);
        Self::Series(u8::try_from(index % usize::from(colours)).unwrap_or(0))
    }
}

impl vt_canvas::Role for Role {
    /// Filled cells take `#`, a bar done `x`, under way `*` and critical `@` in ASCII, so states differ without colour, and a
    /// series the one of its number.
    fn texture(self) -> u8 {
        match self {
            Self::Done => 5,
            Self::Active => 2,
            Self::Critical => 4,
            Self::Series(number) => number,
            Self::Plain | Self::Node | Self::Edge | Self::Label | Self::Group | Self::Code | Self::Grid => 0,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn series_start_over_after_the_colours_of_their_kind_and_never_pass_the_most() {
        let numbered = |colours| [0, 1, 7, 8, 12, 13].map(|index| Role::series(index, colours));

        assert_eq!(numbered(8), [0, 1, 7, 0, 4, 5].map(Role::Series));
        assert_eq!(numbered(u8::MAX), [0, 1, 7, 8, 0, 1].map(Role::Series));
    }
}
