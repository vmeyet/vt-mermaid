//! Mermaid's architecture db (`architectureDb.ts`): what `populateDb` makes of the statements, once the whole source
//! parsed.

use super::lexer::Side;

/// An architecture diagram as mermaid's db holds it once the source is read.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(in crate::architecture) struct ArchitectureDiagram {
    pub(in crate::architecture) groups: Vec<Group>,
    /// The services, then the junctions, each in the order the source declares them.
    pub(in crate::architecture) nodes: Vec<Node>,
    pub(in crate::architecture) edges: Vec<Edge>,
    pub(in crate::architecture) alignments: Vec<Alignment>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(in crate::architecture) struct Group {
    pub(in crate::architecture) id: String,
    pub(in crate::architecture) icon: Option<String>,
    pub(in crate::architecture) title: Option<String>,
    /// The group holding it.
    pub(in crate::architecture) parent: Option<String>,
}

/// A service or a junction.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(in crate::architecture) struct Node {
    pub(in crate::architecture) id: String,
    pub(in crate::architecture) kind: NodeKind,
    /// The group holding it.
    pub(in crate::architecture) group: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(in crate::architecture) enum NodeKind {
    Service {
        icon: Option<Icon>,
        title: Option<String>,
    },
    /// A point edges meet at, drawn without a box.
    Junction,
}

/// What a service shows above its title.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(in crate::architecture) enum Icon {
    /// `(name)`: an icon by its name, such as `database` or `logos:aws-s3`.
    Named(String),
    /// `"text"`: text in place of an icon.
    Text(String),
}

/// An edge between two nodes, each end at a side of its node.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(in crate::architecture) struct Edge {
    pub(in crate::architecture) from: End,
    pub(in crate::architecture) to: End,
    pub(in crate::architecture) title: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(in crate::architecture) struct End {
    pub(in crate::architecture) id: String,
    pub(in crate::architecture) side: Side,
    /// Whether an arrow points at this end.
    pub(in crate::architecture) arrow: bool,
    /// `{group}`: the edge ends at the frame of the group holding the node.
    pub(in crate::architecture) at_group: bool,
}

/// `align row` or `align column`: nodes the layout keeps on one line.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(in crate::architecture) struct Alignment {
    pub(in crate::architecture) axis: Axis,
    pub(in crate::architecture) members: Vec<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(in crate::architecture) enum Axis {
    Row,
    Column,
}

/// What the grammar hands the db: each kind of statement in the order the source writes them.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(super) struct Statements {
    pub(super) groups: Vec<Group>,
    pub(super) services: Vec<Node>,
    pub(super) junctions: Vec<Node>,
    pub(super) edges: Vec<Edge>,
    pub(super) alignments: Vec<Alignment>,
}

/// Applies `statements` as `populateDb` does: groups first, then services, junctions, edges and alignments.
pub(super) fn apply(statements: Statements) -> ArchitectureDiagram {
    let Statements { groups, services, junctions, edges, alignments } = statements;
    ArchitectureDiagram { groups, nodes: services.into_iter().chain(junctions).collect(), edges, alignments }
}
