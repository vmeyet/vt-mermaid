//! Mermaid's architecture db (`architectureDb.ts`): what `populateDb` makes of the statements, once the whole source
//! parsed.

use std::collections::{HashMap, HashSet};

use super::lexer::Side;
use super::{Invalid, Limits};
use crate::error::Error;

/// An architecture diagram as mermaid's db holds it once the source is read.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(in crate::architecture) struct ArchitectureDiagram {
    pub(in crate::architecture) groups: Vec<Group>,
    /// The services, then the junctions, each in the order the source declares them.
    pub(in crate::architecture) nodes: Vec<Node>,
    pub(in crate::architecture) edges: Vec<Edge>,
    pub(in crate::architecture) alignments: Vec<Alignment>,
    /// The text of its last `title`, which mermaid's common db keeps.
    pub(in crate::architecture) title: Option<String>,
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
    pub(super) title: Option<String>,
}

/// Applies `statements` as `populateDb` does: groups first, then services, junctions, edges and alignments, each
/// refused as mermaid's db refuses it, or once the diagram holds more than `limits` allow.
pub(super) fn apply(statements: Statements, limits: Limits) -> Result<ArchitectureDiagram, Error> {
    let Statements { groups, services, junctions, edges, alignments, title } = statements;
    let nodes: Vec<Node> = services.into_iter().chain(junctions).collect();
    let mut ids = Ids { limit: limits.nodes, kinds: HashMap::new() };
    for group in &groups {
        ids.register(&group.id, group.parent.as_deref(), Registered::Group)?;
    }
    for node in &nodes {
        ids.register(&node.id, node.group.as_deref(), Registered::Node { group: node.group.as_deref() })?;
    }
    for (count, edge) in (1..).zip(&edges) {
        if count > limits.edges {
            return Err(Error::TooManyEdges { edges: count });
        }
        ids.check_edge(edge)?;
    }
    for alignment in &alignments {
        ids.check_alignment(alignment)?;
    }
    Ok(ArchitectureDiagram { groups, nodes, edges, alignments, title })
}

/// What an id names in mermaid's db.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Registered<'a> {
    Group,
    /// A service or a junction, and the group holding it.
    Node {
        group: Option<&'a str>,
    },
}

/// The ids declared so far, each with what it names.
#[derive(Debug)]
struct Ids<'a> {
    /// Most groups and nodes together.
    limit: usize,
    kinds: HashMap<&'a str, Registered<'a>>,
}

impl<'a> Ids<'a> {
    /// `id`, held by the group `parent` if any, as `addGroup`, `addService` and `addJunction` check it.
    fn register(&mut self, id: &'a str, parent: Option<&str>, kind: Registered<'a>) -> Result<(), Error> {
        let count = self.kinds.len() + 1;
        if count > self.limit {
            return Err(Error::TooManyNodes { nodes: count });
        }
        if self.kinds.contains_key(id) {
            return Err(Invalid::Taken { id: id.to_owned() }.into());
        }
        if let Some(parent) = parent {
            if parent == id {
                return Err(Invalid::InItself { id: id.to_owned() }.into());
            }
            if self.kinds.get(parent) != Some(&Registered::Group) {
                return Err(Invalid::NoGroup { id: id.to_owned(), parent: parent.to_owned() }.into());
            }
        }
        self.kinds.insert(id, kind);
        Ok(())
    }

    /// The group holding the node `id`; refused when `id` names no service or junction.
    fn group_of(&self, id: &str) -> Result<Option<&'a str>, Invalid> {
        match self.kinds.get(id) {
            Some(&Registered::Node { group }) => Ok(group),
            _ => Err(Invalid::NotANode { id: id.to_owned() }),
        }
    }

    /// `addEdge`: both ends services or junctions, and a `{group}` end only on an edge leaving its group.
    fn check_edge(&self, edge: &Edge) -> Result<(), Invalid> {
        let (from, to) = (self.group_of(&edge.from.id)?, self.group_of(&edge.to.id)?);
        if from.is_none() || from != to {
            return Ok(());
        }
        match [&edge.from, &edge.to].into_iter().find(|end| end.at_group) {
            Some(end) => Err(Invalid::SameGroup { id: end.id.clone() }),
            None => Ok(()),
        }
    }

    /// `addLayoutHint`: each member a service or a junction, named once.
    fn check_alignment(&self, alignment: &Alignment) -> Result<(), Invalid> {
        let mut seen = HashSet::new();
        for member in &alignment.members {
            self.group_of(member)?;
            if !seen.insert(member) {
                return Err(Invalid::Repeated { id: member.clone() });
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::super::parse;
    use super::*;

    fn read(body: &str) -> Result<ArchitectureDiagram, Error> {
        parse(&format!("architecture-beta\n{body}"), Limits::DRAWN)
    }

    fn invalid(invalid: Invalid) -> Result<ArchitectureDiagram, Error> {
        Err(invalid.into())
    }

    fn id(id: &str) -> String {
        id.to_owned()
    }

    #[test]
    fn services_come_before_junctions_whatever_the_order_written() {
        let diagram = read("  junction j\n  service s\n").unwrap();

        assert_eq!(diagram.nodes.iter().map(|node| node.id.as_str()).collect::<Vec<_>>(), ["s", "j"]);
    }

    #[test]
    fn a_node_may_sit_in_a_group_declared_after_it_but_a_group_may_not() {
        assert!(read("  service a in g\n  group g\n").is_ok());
        assert_eq!(read("  group a in g\n  group g\n"), invalid(Invalid::NoGroup { id: id("a"), parent: id("g") }));
    }

    #[test]
    fn an_id_declared_twice_is_refused_whatever_it_names() {
        assert_eq!(read("  service a\n  junction a\n"), invalid(Invalid::Taken { id: id("a") }));
        assert_eq!(read("  service g\n  group g\n"), invalid(Invalid::Taken { id: id("g") }));
    }

    #[test]
    fn only_another_group_may_hold_a_node_or_a_group() {
        assert_eq!(read("  service s\n  junction j in s\n"), invalid(Invalid::NoGroup { id: id("j"), parent: id("s") }));
        assert_eq!(read("  group g in g\n"), invalid(Invalid::InItself { id: id("g") }));
    }

    #[test]
    fn an_edge_end_naming_a_group_or_nothing_is_refused() {
        assert_eq!(read("  group g\n  service a\n  a:L -- R:g\n"), invalid(Invalid::NotANode { id: id("g") }));
        assert_eq!(read("  service a\n  x:L -- R:a\n"), invalid(Invalid::NotANode { id: id("x") }));
    }

    #[test]
    fn a_group_end_is_refused_only_on_an_edge_inside_one_group() {
        let grouped = "  group g\n  group h\n  service a in g\n  service b in g\n  service c in h\n  service d\n";

        assert_eq!(read(&format!("{grouped}  a:L -- R:b{{group}}\n")), invalid(Invalid::SameGroup { id: id("b") }));
        assert!(read(&format!("{grouped}  a{{group}}:L -- R:c{{group}}\n  a{{group}}:L -- R:d\n")).is_ok());
    }

    #[test]
    fn an_alignment_names_only_nodes_each_once() {
        assert_eq!(read("  group g\n  service a\n  align row a g\n"), invalid(Invalid::NotANode { id: id("g") }));
        assert_eq!(read("  service a\n  align row a a\n"), invalid(Invalid::Repeated { id: id("a") }));
    }
}
