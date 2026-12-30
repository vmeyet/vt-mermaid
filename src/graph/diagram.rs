//! A graph as a diagram kind reads it: nodes, groups, edges and invisible links, laid out and drawn alike whatever
//! the kind.

use vt_canvas::{Direction, LineKind, Shape, Symbol, Tip};

use super::repeat;
use crate::label::{Label, Wrap};
use crate::markup::Markup;
use crate::source::url::Url;
use crate::style::Style;

/// A graph as a diagram kind reads it, its text already cut into lines.
#[derive(Debug, Clone)]
pub(crate) struct Diagram {
    pub(crate) nodes: Vec<Node>,
    pub(crate) groups: Vec<Group>,
    pub(crate) edges: Vec<Edge>,
    /// Links that shape the layout and are never drawn (a flowchart's `A ~~~ B`).
    pub(crate) invisible: Vec<Invisible>,
    pub(crate) flow: Direction,
    /// How its nodes' text is cut into lines.
    pub(crate) wrap: Wrap,
    pub(crate) layout: Layout,
    /// Drawn over the drawing, wrapped to its width.
    pub(crate) title: Option<String>,
}

/// How the blocks of each group are placed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Layout {
    /// In ranks going the group's way, each link at least one rank on.
    Layered,
    /// On rows and columns, each edge's other end past the side it names (`Edge::sides`), as an architecture
    /// diagram places its services.
    Grid,
    /// Where its source puts them, as a block diagram's: nothing is left to lay out.
    Placed,
}

#[derive(Debug, Clone)]
pub(crate) struct Node {
    pub(crate) id: String,
    /// Its text as the source gives it, before it is cut into lines.
    pub(crate) text: String,
    /// The emphasis its text is written with.
    pub(crate) markup: Markup,
    pub(crate) label: Label,
    /// Text under its label, each in a compartment of its own below a rule, left-aligned: a class's attributes and
    /// methods, an entity's attributes.
    pub(crate) compartments: Vec<Label>,
    pub(crate) figure: Figure,
    /// The innermost group holding it.
    pub(crate) group: Option<usize>,
    /// Its place among the nodes in the order the source first names them.
    pub(crate) order: usize,
    /// What the source's styles ask for its border, its text and inside it.
    pub(crate) style: Style,
    /// The URL every cell of it links to.
    pub(crate) url: Option<Url>,
}

/// What a node is drawn as.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Figure {
    /// An outline around its label.
    Shape(Shape),
    /// A box around its label, a hollow arrow head in the middle of each side it points out of: a block arrow.
    Pointing(Ways),
    /// One cell, its label left out: every edge joins that cell, from any side.
    Symbol(Symbol),
    /// One cell edges meet at, drawn as a dot over the lines meeting there so it reads apart from a crossing, its
    /// label left out.
    Junction,
    /// A heavy bar across the flow of the group holding it, `length` cells long, its label left out.
    Bar { length: u16 },
}

impl Figure {
    /// Whether the node draws its label.
    pub(crate) fn shows_label(self) -> bool {
        matches!(self, Self::Shape(_) | Self::Pointing(_))
    }
}

/// The sides a pointing box points out of.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub(crate) struct Ways {
    pub(crate) up: bool,
    pub(crate) right: bool,
    pub(crate) down: bool,
    pub(crate) left: bool,
}

/// A group of nodes framed together: a subgraph, a composite state.
#[derive(Debug, Clone)]
pub(crate) struct Group {
    pub(crate) id: String,
    pub(crate) title: Label,
    pub(crate) parent: Option<usize>,
    /// The way its ranks go: its own direction, else its parent's.
    pub(crate) flow: Direction,
    pub(crate) kind: GroupKind,
    /// What the source's styles ask for its frame and its title.
    pub(crate) style: Style,
}

/// How a group shows what it holds.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum GroupKind {
    /// A frame with its title: a subgraph, a composite state.
    Framed,
    /// A concurrent region of the group holding it: no frame, a dashed line between it and the regions beside it.
    Region,
    /// No frame and no room around: it only keeps its blocks together, as a state and its notes.
    Bare,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub(crate) enum End {
    Node(usize),
    Group(usize),
}

#[derive(Debug, Clone)]
pub(crate) struct Edge {
    pub(crate) from: End,
    pub(crate) to: End,
    pub(crate) label: Option<Label>,
    /// One line of text drawn beside it near its source, and near its target: a class relation's cardinalities.
    pub(crate) start_label: Option<Label>,
    pub(crate) end_label: Option<Label>,
    /// How many edges of the source it stands for: past one, its label ends with that count.
    pub(crate) times: usize,
    pub(crate) kind: LineKind,
    /// What it draws where it leaves its source, and where it meets its target.
    pub(crate) start: Head,
    pub(crate) end: Head,
    /// The sides it leaves its source and joins its target through, when the source names them.
    pub(crate) sides: Option<Sides>,
    /// What the source's styles ask for its line, its tips and its label.
    pub(crate) style: Style,
}

impl Edge {
    /// A light line from `from` to `to`, with no text, head nor style.
    pub(crate) fn between(from: End, to: End) -> Self {
        Self {
            from,
            to,
            label: None,
            start_label: None,
            end_label: None,
            times: 1,
            kind: LineKind::Light,
            start: Head::None,
            end: Head::None,
            sides: None,
            style: Style::default(),
        }
    }
}

/// The side of its source an edge leaves through and the side of its target it joins, each the way out of its block.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub(crate) struct Sides {
    pub(crate) from: Direction,
    pub(crate) to: Direction,
}

/// What an edge draws where it meets a node.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub(crate) enum Head {
    /// The line runs on to the node's border.
    None,
    /// An arrow on the cell next to the node, a flowchart's `-->`.
    Arrow,
    /// Tips on the cells next to the node, the nearest first: a class relation's head, a crow's foot.
    Tips(&'static [Tip]),
}

impl Head {
    /// Cells next to the node the edge runs straight through, so its tips stand on a straight line.
    pub(crate) fn straight(self) -> u16 {
        u16::try_from(self.tips().len()).unwrap_or(u16::MAX)
    }

    /// What it draws on the cells next to the node, the nearest first.
    pub(crate) const fn tips(self) -> &'static [Tip] {
        match self {
            Self::None => &[],
            Self::Arrow => &[Tip::Arrow],
            Self::Tips(tips) => tips,
        }
    }

    /// Whether the edges ending on this head at one side of a node gather into one trunk with one head, as UML
    /// draws inheritance: a hollow head does.
    pub(crate) const fn gathers(self) -> bool {
        matches!(self, Self::Tips([Tip::Triangle]))
    }
}

/// An invisible link between two nodes or groups.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Invisible {
    pub(crate) from: End,
    pub(crate) to: End,
    /// The sides it would leave and join through, which place its ends on a grid as an edge's do.
    pub(crate) sides: Option<Sides>,
}

impl Diagram {
    /// Its nodes' text and its loops' labels cut into lines again, as `wrap` says.
    pub(crate) fn wrapped(&self, wrap: Wrap) -> Self {
        let nodes = self.nodes.iter().map(|node| Node { label: node.label_wrapped_as(wrap), ..node.clone() }).collect();
        let mut wrapped = Self { nodes, wrap, ..self.clone() };
        for (edge, written) in wrapped.edges.iter_mut().zip(&self.edges).filter(|(_, written)| self.goes_round(written)) {
            edge.label = repeat::rewrapped(written, wrap);
        }
        wrapped
    }

    /// Whether `edge` goes from a block back to itself and is laid out with it, its label on as many lines as a node's:
    /// neither when the source names its sides nor when it places the blocks.
    pub(crate) fn goes_round(&self, edge: &Edge) -> bool {
        let boxed = match edge.from {
            End::Node(node) => self.nodes[node].figure.shows_label(),
            End::Group(_) => true,
        };
        edge.from == edge.to && edge.sides.is_none() && self.layout != Layout::Placed && boxed
    }

    /// Its ranks and those of its groups turned where they go sideways: down where they go right, up where they go left.
    pub(crate) fn turned_upright(&self) -> Self {
        let turned = |flow: Direction| match flow {
            Direction::Right => Direction::Down,
            Direction::Left => Direction::Up,
            other => other,
        };
        let groups = self.groups.iter().map(|group| Group { flow: turned(group.flow), ..group.clone() }).collect();
        Self { groups, flow: turned(self.flow), ..self.clone() }
    }

    /// Whether its ranks, or those of one of its groups, go left or right.
    pub(crate) fn flows_sideways(&self) -> bool {
        let sideways = |flow: Direction| matches!(flow, Direction::Left | Direction::Right);
        sideways(self.flow) || self.groups.iter().any(|group| sideways(group.flow))
    }

    /// The innermost group holding `end`.
    pub(crate) fn container(&self, end: End) -> Option<usize> {
        match end {
            End::Node(node) => self.nodes[node].group,
            End::Group(group) => self.groups[group].parent,
        }
    }

    /// The direction ranks go in the group holding `end`.
    pub(crate) fn flow_around(&self, end: End) -> Direction {
        self.container(end).map_or(self.flow, |group| self.groups[group].flow)
    }

    /// The direction ranks go in the innermost group holding both ends, which is where an edge between them is
    /// laid out.
    pub(crate) fn flow_between(&self, from: End, to: End) -> Direction {
        let around_to: Vec<usize> = self.holders(to).collect();
        self.holders(from).find(|group| around_to.contains(group)).map_or(self.flow, |group| self.groups[group].flow)
    }

    /// Whether `group` holds `end`, at any depth.
    pub(crate) fn holds(&self, group: usize, end: End) -> bool {
        self.holders(end).any(|holder| holder == group)
    }

    /// The groups holding `end`, the innermost first.
    fn holders(&self, end: End) -> impl Iterator<Item = usize> {
        std::iter::successors(self.container(end), |&group| self.groups[group].parent).take(self.groups.len() + 1)
    }

    pub(crate) fn name(&self, end: End) -> &str {
        match end {
            End::Node(node) => &self.nodes[node].id,
            End::Group(group) => &self.groups[group].id,
        }
    }
}

impl Node {
    /// Its text cut into lines as `wrap` says, none when its figure leaves its label out.
    fn label_wrapped_as(&self, wrap: Wrap) -> Label {
        if self.figure.shows_label() { Label::wrapped_as(&self.text, self.markup, wrap) } else { Label::default() }
    }
}
