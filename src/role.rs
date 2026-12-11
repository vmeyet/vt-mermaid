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
    /// A gantt chart's bar for a task done.
    Done,
    /// A gantt chart's bar for a task under way.
    Active,
    /// A gantt chart's bar for a critical task, whatever else it is.
    Critical,
}

impl vt_canvas::Role for Role {
    /// Filled cells take `#`, a bar done `x`, under way `*` and critical `@` in ASCII, so states differ without colour.
    fn texture(self) -> u8 {
        match self {
            Self::Done => 5,
            Self::Active => 2,
            Self::Critical => 4,
            Self::Plain | Self::Node | Self::Edge | Self::Label | Self::Group | Self::Code => 0,
        }
    }
}
