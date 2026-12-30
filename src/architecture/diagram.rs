//! The architecture diagram as the parser reads it, turned into the graph drawn: services as boxes under their
//! icon's name, junctions as the cells their edges meet at, groups as frames, edges through the sides they name, on
//! a grid.

use std::collections::HashMap;

use vt_canvas::{Direction, LineKind, Shape};

use super::parse::{self, Alignment, ArchitectureDiagram, Axis, Icon, Limits, NodeKind, Side};
use crate::error::{Error, MAX_EDGES};
use crate::graph::diagram::{Diagram, Edge, End, Figure, Group, GroupKind, Head, Invisible, Layout, Node, Sides};
use crate::label::{Label, Wrap};
use crate::markup::Markup;
use crate::settings::LongWords;
use crate::settings::Styles;
use crate::source::{Prepared, entity};
use crate::style::Style;

/// Reads `prepared`, refusing anything but an architecture diagram within the limits `render` draws.
pub(crate) fn read(prepared: &Prepared, _styles: Styles) -> Result<Diagram, Error> {
    Ok(graph(&parse::read(prepared, Limits::DRAWN)?))
}

fn graph(diagram: &ArchitectureDiagram) -> Diagram {
    let group_index: HashMap<&str, usize> = diagram.groups.iter().enumerate().map(|(index, group)| (group.id.as_str(), index)).collect();
    let in_group = |id: Option<&String>| id.and_then(|id| group_index.get(id.as_str()).copied());
    let groups = diagram
        .groups
        .iter()
        .map(|group| Group {
            id: group.id.clone(),
            title: Label::single_line(
                &tagged(group.icon.as_deref().map(icon_name), group.title.as_deref().unwrap_or_default()).join(" "),
                Markup::Markdown,
            ),
            parent: in_group(group.parent.as_ref()),
            flow: Direction::Down,
            kind: GroupKind::Framed,
        })
        .collect();
    let nodes: Vec<Node> =
        diagram.nodes.iter().enumerate().map(|(order, node)| self::node(node, in_group(node.group.as_ref()), order)).collect();
    let node_index: HashMap<&str, usize> = nodes.iter().enumerate().map(|(index, node)| (node.id.as_str(), index)).collect();
    let end = |end: &parse::End| {
        let node = *node_index.get(end.id.as_str())?;
        let frame = nodes[node].group.filter(|_| end.at_group);
        Some(frame.map_or(End::Node(node), End::Group))
    };
    let edges = diagram.edges.iter().filter_map(|edge| Some(self::edge(edge, end(&edge.from)?, end(&edge.to)?))).collect();
    let invisible = diagram.alignments.iter().flat_map(|alignment| aligned(alignment, &node_index)).take(MAX_HINTS).collect();
    let title = diagram
        .title
        .as_deref()
        .map(entity::decoded)
        .filter(|title| !title.is_empty())
        .map(|title| Label::single_line(&title, Markup::None));
    Diagram { nodes, groups, edges, invisible, flow: Direction::Down, wrap: Wrap::wide(LongWords::Break), layout: Layout::Grid, title }
}

/// Alignments are hints: past this many links between their members, the rest are left out, so the work to place
/// them stays bounded.
const MAX_HINTS: usize = MAX_EDGES;

/// An invisible link from each member of `alignment` to the next: from its right side to the next one's left in a
/// row, from its bottom to the next one's top in a column.
fn aligned(alignment: &Alignment, node_index: &HashMap<&str, usize>) -> Vec<Invisible> {
    let sides = match alignment.axis {
        Axis::Row => Sides { from: Direction::Right, to: Direction::Left },
        Axis::Column => Sides { from: Direction::Down, to: Direction::Up },
    };
    let members: Vec<usize> = alignment.members.iter().filter_map(|member| node_index.get(member.as_str()).copied()).collect();
    members.windows(2).map(|pair| Invisible { from: End::Node(pair[0]), to: End::Node(pair[1]), sides: Some(sides) }).collect()
}

/// A service is a box, its icon's name over its title, else its id; a junction the cell its edges meet at.
fn node(node: &parse::Node, group: Option<usize>, order: usize) -> Node {
    let (text, figure) = match &node.kind {
        NodeKind::Service { icon, title } => {
            let icon = icon.as_ref().map(|icon| match icon {
                Icon::Named(name) => icon_name(name),
                Icon::Text(text) => text,
            });
            (tagged(icon, title.as_deref().unwrap_or(&node.id)).join("\n"), Figure::Shape(Shape::Rectangle))
        }
        NodeKind::Junction => (String::new(), Figure::Junction),
    };
    let label = if figure.shows_label() { Label::wrapped(&text, Markup::Markdown) } else { Label::default() };
    Node {
        id: node.id.clone(),
        label,
        text,
        markup: Markup::Markdown,
        compartments: Vec::new(),
        figure,
        group,
        order,
        style: Style::default(),
        url: None,
    }
}

/// An icon's name without the set it comes from: `aws-s3` for `logos:aws-s3`.
fn icon_name(name: &str) -> &str {
    name.rsplit(':').next().unwrap_or(name)
}

/// The icon's name in brackets, the way a cell can show an icon, then the title, each when there is one.
fn tagged(icon: Option<&str>, title: &str) -> Vec<String> {
    let title = Some(entity::decoded(title)).filter(|title| !title.is_empty());
    icon.map(|icon| format!("[{icon}]")).into_iter().chain(title).collect()
}

fn edge(edge: &parse::Edge, from: End, to: End) -> Edge {
    let arrow = |end: &parse::End| if end.arrow { Head::Arrow } else { Head::None };
    Edge {
        from,
        to,
        label: edge.title.as_deref().map(|title| Label::single_line(&entity::decoded(title), Markup::Markdown)),
        start_label: None,
        end_label: None,
        times: 1,
        kind: LineKind::Light,
        start: arrow(&edge.from),
        end: arrow(&edge.to),
        sides: Some(Sides { from: side(edge.from.side), to: side(edge.to.side) }),
        style: Style::default(),
    }
}

fn side(side: Side) -> Direction {
    match side {
        Side::Left => Direction::Left,
        Side::Right => Direction::Right,
        Side::Top => Direction::Up,
        Side::Bottom => Direction::Down,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::architecture::read_source as read;

    fn label(diagram: &Diagram, id: &str) -> Vec<String> {
        diagram.nodes.iter().find(|node| node.id == id).unwrap().label.lines.clone()
    }

    #[test]
    fn a_title_reads_markdown_and_shows_tags_as_written() {
        let diagram =
            read("architecture-beta\n  group g[**g** <b>h</b>]\n  service s[*s* t_u_v] in g\n  service t[T]\n  s:R -[**e**]- L:t").unwrap();

        assert_eq!((label(&diagram, "s"), diagram.groups[0].title.lines[0].as_str()), (vec!["s t_u_v".to_owned()], "g <b>h</b>"));
        assert_eq!(diagram.edges[0].label.as_ref().map(|label| label.lines[0].as_str()), Some("e"));
    }

    #[test]
    fn a_service_shows_its_icon_s_name_over_its_title_else_its_id() {
        let diagram =
            read("architecture-beta\n  service db(database)[Main DB]\n  service s3(logos:aws-s3)\n  service plain[Plain]").unwrap();

        assert_eq!(label(&diagram, "db"), ["[database]", "Main DB"]);
        assert_eq!(label(&diagram, "s3"), ["[aws-s3]", "s3"]);
        assert_eq!(label(&diagram, "plain"), ["Plain"]);
    }

    #[test]
    fn a_service_s_icon_text_stands_where_an_icon_would() {
        let diagram = read("architecture-beta\n  service queue \"Q\"[Queue]").unwrap();

        assert_eq!(label(&diagram, "queue"), ["[Q]", "Queue"]);
    }

    #[test]
    fn a_junction_is_a_point_without_a_label() {
        let diagram = read("architecture-beta\n  junction j").unwrap();

        assert_eq!((diagram.nodes[0].figure, diagram.nodes[0].label.clone()), (Figure::Junction, Label::default()));
    }

    #[test]
    fn a_group_is_a_frame_titled_after_its_icon_and_held_by_its_parent() {
        let diagram = read("architecture-beta\n  group cloud(logos:aws)[Cloud]\n  group api[API] in cloud").unwrap();

        let titles: Vec<&str> = diagram.groups.iter().map(|group| group.title.lines[0].as_str()).collect();
        assert_eq!(titles, ["[aws] Cloud", "API"]);
        assert_eq!(diagram.groups[1].parent, Some(0));
    }

    #[test]
    fn an_edge_keeps_its_sides_arrows_and_title() {
        let diagram = read("architecture-beta\n  service a\n  service b\n  a:R -[calls]-> L:b").unwrap();

        let edge = &diagram.edges[0];
        assert_eq!(edge.sides, Some(Sides { from: Direction::Right, to: Direction::Left }));
        assert_eq!((edge.start, edge.end), (Head::None, Head::Arrow));
        assert_eq!(edge.label.as_ref().map(|label| label.lines.clone()), Some(vec!["calls".to_owned()]));
    }

    #[test]
    fn a_group_end_joins_the_frame_of_the_group_holding_the_node() {
        let source = "architecture-beta\n  group g\n  service a in g\n  service b\n  a{group}:R --> L:b";

        let diagram = read(source).unwrap();

        assert_eq!((diagram.edges[0].from, diagram.edges[0].to), (End::Group(0), End::Node(1)));
    }

    #[test]
    fn an_alignment_links_each_member_to_the_next_through_the_sides_of_its_axis() {
        let diagram = read("architecture-beta\n  service a\n  service b\n  service c\n  align row a b c\n  align column c a").unwrap();

        let right = Some(Sides { from: Direction::Right, to: Direction::Left });
        let down = Some(Sides { from: Direction::Down, to: Direction::Up });
        assert_eq!(
            diagram.invisible,
            [
                Invisible { from: End::Node(0), to: End::Node(1), sides: right },
                Invisible { from: End::Node(1), to: End::Node(2), sides: right },
                Invisible { from: End::Node(2), to: End::Node(0), sides: down },
            ]
        );
    }

    fn row_of(members: usize) -> String {
        let services: String = (0..members).map(|index| format!("  service s{index}\n")).collect();
        let row: String = (0..members).map(|index| format!(" s{index}")).collect();
        format!("architecture-beta\n{services}  align row{row}")
    }

    #[test]
    fn alignments_give_at_most_max_hints_links_the_rest_left_out() {
        assert_eq!(read(&row_of(MAX_HINTS + 1)).unwrap().invisible.len(), MAX_HINTS);
        assert_eq!(read(&row_of(MAX_HINTS + 2)).unwrap().invisible.len(), MAX_HINTS);
    }
}
