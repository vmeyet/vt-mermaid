//! Agreement with mermaid itself on every corpus architecture diagram, from the oracle's committed results: level A
//! (accepts and refuses the same sources) and level B (the same groups, services, junctions, edges and alignments).

use serde_json::Value;

use super::db::{ArchitectureDiagram, Axis, End, Icon, NodeKind};
use super::lexer::Side;
use super::{Limits, parse};
use crate::agreement::{assert_agrees, optional, sanitized, text};

/// Mermaid has no limit of its own on an architecture diagram.
const MERMAID: Limits = Limits { bytes: usize::MAX, nodes: usize::MAX, edges: usize::MAX };

#[test]
fn the_parser_agrees_with_mermaid_on_the_corpus() {
    assert_agrees("architecture", |source| parse(source, MERMAID), meaning_of, comparable);
}

/// The oracle's meaning, each part one line, texts made comparable.
fn comparable(meaning: &Value) -> Vec<String> {
    let list = |key: &str| meaning[key].as_array().unwrap().iter();
    let end = |end: &Value| format!("{:?} {} {} {}", text(&end["id"]), text(&end["dir"]), end["into"], end["group"]);
    list("groups")
        .map(|group| {
            format!("group {:?} {:?} {:?} {:?}", text(&group["id"]), text(&group["icon"]), text(&group["title"]), text(&group["parent"]))
        })
        .chain(list("services").map(|service| {
            format!(
                "service {:?} {:?} {:?} {:?} {:?}",
                text(&service["id"]),
                text(&service["icon"]),
                text(&service["iconText"]),
                text(&service["title"]),
                text(&service["group"])
            )
        }))
        .chain(list("junctions").map(|junction| format!("junction {:?} {:?}", text(&junction["id"]), text(&junction["group"]))))
        .chain(list("edges").map(|edge| format!("edge {} {} {:?}", end(&edge["lhs"]), end(&edge["rhs"]), text(&edge["title"]))))
        .chain(list("alignments").map(|alignment| {
            let members: Vec<String> = alignment["members"].as_array().unwrap().iter().map(text).collect();
            format!("align {} {members:?}", text(&alignment["direction"]))
        }))
        .collect()
}

fn meaning_of(diagram: &ArchitectureDiagram) -> Vec<String> {
    let end = |end: &End| format!("{:?} {} {} {}", sanitized(&end.id), side_name(end.side), end.arrow, end.at_group);
    let groups = diagram.groups.iter().map(|group| {
        format!(
            "group {:?} {:?} {:?} {:?}",
            sanitized(&group.id),
            optional(group.icon.as_deref()),
            optional(group.title.as_deref()),
            optional(group.parent.as_deref())
        )
    });
    let nodes = diagram.nodes.iter().map(|node| match &node.kind {
        NodeKind::Service { icon, title } => {
            let (named, text) = match icon {
                Some(Icon::Named(name)) => (Some(name.as_str()), None),
                Some(Icon::Text(text)) => (None, Some(text.as_str())),
                None => (None, None),
            };
            format!(
                "service {:?} {:?} {:?} {:?} {:?}",
                sanitized(&node.id),
                optional(named),
                optional(text),
                optional(title.as_deref()),
                optional(node.group.as_deref())
            )
        }
        NodeKind::Junction => format!("junction {:?} {:?}", sanitized(&node.id), optional(node.group.as_deref())),
    });
    let edges =
        diagram.edges.iter().map(|edge| format!("edge {} {} {:?}", end(&edge.from), end(&edge.to), optional(edge.title.as_deref())));
    let alignments = diagram.alignments.iter().map(|alignment| {
        let members: Vec<String> = alignment.members.iter().map(|member| sanitized(member)).collect();
        format!("align {} {members:?}", axis_name(alignment.axis))
    });
    groups.chain(nodes).chain(edges).chain(alignments).collect()
}

fn side_name(side: Side) -> &'static str {
    match side {
        Side::Left => "L",
        Side::Right => "R",
        Side::Top => "T",
        Side::Bottom => "B",
    }
}

fn axis_name(axis: Axis) -> &'static str {
    match axis {
        Axis::Row => "row",
        Axis::Column => "column",
    }
}
