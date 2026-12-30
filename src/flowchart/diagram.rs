//! The flowchart as the parser reads it, turned into the graph drawn: nodes, groups, edges and invisible links.

use std::collections::{HashMap, HashSet};

use vt_canvas::{Direction, LineKind};

use super::parse::{self, Arrow, Flowchart, Limits, Stroke};
use super::shape;
use crate::error::Error;
use crate::graph::containment::{Listing, holders};
use crate::graph::diagram::{Diagram, Edge, End, Figure, Group, GroupKind, Head, Invisible, Layout, Node};
use crate::label::{Label, Wrap};
use crate::settings::{LongWords, Styles};
use crate::source::Prepared;
use crate::style::Style;

/// Reads `prepared`, refusing anything but a flowchart within the limits `render` draws, its styles drawn or not as
/// `styles` says.
pub(crate) fn read(prepared: &Prepared, styles: Styles) -> Result<Diagram, Error> {
    Ok(diagram(&parse::read(prepared, Limits::DRAWN)?, styles))
}

/// A node named like a subgraph is that subgraph, as mermaid merges them.
fn diagram(flowchart: &Flowchart, styles: Styles) -> Diagram {
    let mut subgraphs: Vec<&parse::Subgraph> = flowchart.subgraphs.iter().collect();
    subgraphs.sort_by_key(|subgraph| subgraph.opened);
    let flow = direction(flowchart.direction);
    let holder_of = holders_as_opened(flowchart, &subgraphs);
    let groups = groups(&subgraphs, &holder_of, flow, |subgraph| styles.drawn(|| flowchart.subgraph_style(subgraph)));
    let named_groups: HashSet<&str> = groups.iter().map(|group| group.id.as_str()).collect();
    let nodes: Vec<Node> = flowchart
        .nodes
        .iter()
        .filter(|node| !named_groups.contains(node.id.as_str()))
        .enumerate()
        .map(|(order, node)| Node {
            id: node.id.clone(),
            text: node.text.shown(),
            markup: node.text.markup(),
            label: Label::wrapped(&node.text.shown(), node.text.markup()),
            compartments: Vec::new(),
            figure: Figure::Shape(shape::named(node.shape.as_deref())),
            group: holder_of.get(node.id.as_str()).copied(),
            order,
            style: styles.drawn(|| flowchart.classes.style(&node.classes, node.own)),
            url: node.url.clone(),
        })
        .collect();
    let ends = Ends { nodes: &nodes, groups: &groups };
    let links: Vec<(End, End, &parse::Edge)> =
        flowchart.edges.iter().filter_map(|edge| Some((ends.named(&edge.start)?, ends.named(&edge.end)?, edge))).collect();
    let (hidden, drawn): (Vec<_>, Vec<_>) = links.into_iter().partition(|(_, _, edge)| edge.link.stroke == Stroke::Invisible);
    let edges = drawn
        .into_iter()
        .map(|(from, to, edge)| {
            self::edge(from, to, edge, styles.drawn(|| Style { fill: None, ..flowchart.default_link.then(edge.own).style() }))
        })
        .collect();
    let invisible = hidden.into_iter().map(|(from, to, _)| Invisible { from, to, sides: None }).collect();
    Diagram { nodes, groups, edges, invisible, flow, wrap: Wrap::wide(LongWords::Break), layout: Layout::Layered, title: None }
}

/// The place in `opened`, the flowchart's subgraphs in the order they open, of the one holding each id.
fn holders_as_opened<'a>(flowchart: &'a Flowchart, opened: &[&parse::Subgraph]) -> HashMap<&'a str, usize> {
    let listings: Vec<Listing<'_>> =
        flowchart.subgraphs.iter().map(|subgraph| Listing { id: &subgraph.id, members: &subgraph.nodes }).collect();
    let place: HashMap<&str, usize> = opened.iter().enumerate().map(|(index, subgraph)| (subgraph.id.as_str(), index)).collect();
    holders(&listings).into_iter().map(|(id, closed)| (id, place[listings[closed].id])).collect()
}

/// A group flows its own way, else its parent's.
fn groups(
    subgraphs: &[&parse::Subgraph],
    holder_of: &HashMap<&str, usize>,
    flow: Direction,
    style_of: impl Fn(&parse::Subgraph) -> Style,
) -> Vec<Group> {
    let parents: Vec<Option<usize>> = subgraphs.iter().map(|subgraph| holder_of.get(subgraph.id.as_str()).copied()).collect();
    let flow_of = |start: usize| {
        let mut chain = std::iter::successors(Some(start), |&index| parents[index]);
        chain.find_map(|index| subgraphs[index].direction.map(direction)).unwrap_or(flow)
    };
    subgraphs
        .iter()
        .enumerate()
        .map(|(index, subgraph)| Group {
            id: subgraph.id.clone(),
            title: Label::single_line(&subgraph.title.shown(), subgraph.title.markup()),
            parent: parents[index],
            flow: flow_of(index),
            kind: GroupKind::Framed,
            style: style_of(subgraph),
        })
        .collect()
}

fn direction(direction: parse::Direction) -> Direction {
    match direction {
        parse::Direction::TB | parse::Direction::TD => Direction::Down,
        parse::Direction::BT => Direction::Up,
        parse::Direction::LR => Direction::Right,
        parse::Direction::RL => Direction::Left,
    }
}

/// What an edge's end names: a node or a group.
#[derive(Debug, Clone, Copy)]
struct Ends<'a> {
    nodes: &'a [Node],
    groups: &'a [Group],
}

impl Ends<'_> {
    fn named(&self, id: &str) -> Option<End> {
        let node = self.nodes.iter().position(|node| node.id == id).map(End::Node);
        node.or_else(|| self.groups.iter().position(|group| group.id == id).map(End::Group))
    }
}

/// Only a pointed head draws an arrow: an open, circle or cross end draws none.
fn edge(from: End, to: End, edge: &parse::Edge, style: Style) -> Edge {
    Edge {
        label: Label::on_edge(&edge.text.shown(), edge.text.markup()),
        kind: match edge.link.stroke {
            Stroke::Thick => LineKind::Heavy,
            Stroke::Dotted => LineKind::Dashed,
            Stroke::Normal | Stroke::Invisible | Stroke::Invalid => LineKind::Light,
        },
        start: if edge.link.arrow == Arrow::DoublePoint { Head::Arrow } else { Head::None },
        end: if matches!(edge.link.arrow, Arrow::Point | Arrow::DoublePoint) { Head::Arrow } else { Head::None },
        style,
        ..Edge::between(from, to)
    }
}

#[cfg(test)]
mod tests {
    use vt_canvas::Shape;

    use super::*;
    use crate::Rgb;
    use crate::flowchart::read_source as read;

    fn node<'a>(diagram: &'a Diagram, id: &str) -> &'a Node {
        diagram.nodes.iter().find(|node| node.id == id).unwrap()
    }

    #[test]
    fn a_nested_group_has_its_parent_and_inherits_its_direction() {
        let source = "flowchart LR\n  subgraph Outer\n    direction TB\n    subgraph Inner\n      A --> B\n    end\n    C\n  end";

        let diagram = read(source).unwrap();

        let groups: Vec<(&str, Option<usize>, Direction)> =
            diagram.groups.iter().map(|group| (group.id.as_str(), group.parent, group.flow)).collect();
        let inner = groups.iter().position(|(id, ..)| *id == "Inner").unwrap();
        let outer = groups.iter().position(|(id, ..)| *id == "Outer").unwrap();
        assert_eq!(groups[inner].1, Some(outer));
        assert_eq!((groups[inner].2, groups[outer].2), (Direction::Down, Direction::Down));
        assert_eq!((node(&diagram, "A").group, node(&diagram, "C").group), (Some(inner), Some(outer)));
    }

    #[test]
    fn of_two_groups_holding_the_same_nodes_the_first_opened_holds_the_other() {
        let source = "flowchart TB\n  subgraph Outer\n    subgraph Middle\n      subgraph Inner\n        A\n      end\n    end\n  end";

        let diagram = read(source).unwrap();

        let parents: Vec<(&str, Option<usize>)> = diagram.groups.iter().map(|group| (group.id.as_str(), group.parent)).collect();
        assert_eq!(parents, [("Outer", None), ("Middle", Some(0)), ("Inner", Some(1))]);
        assert_eq!(node(&diagram, "A").group, Some(2));
    }

    #[test]
    fn an_edge_between_groups_follows_the_flow_of_the_group_holding_both() {
        let source = "flowchart TB\n  A --> B\n  subgraph Side\n    direction LR\n    B --> C\n  end";

        let diagram = read(source).unwrap();

        let end = |id: &str| End::Node(diagram.nodes.iter().position(|node| node.id == id).unwrap());
        assert_eq!(diagram.flow_between(end("A"), end("B")), Direction::Down);
        assert_eq!(diagram.flow_between(end("B"), end("C")), Direction::Right);
    }

    #[test]
    fn an_edge_naming_a_group_ends_on_the_group() {
        let diagram = read("flowchart LR\n  subgraph one\n    A\n  end\n  B --> one").unwrap();

        assert_eq!(diagram.edges[0].to, End::Group(0));
        assert!(diagram.nodes.iter().all(|node| node.id != "one"));
    }

    #[test]
    fn edge_styles_become_line_kinds_and_arrows() {
        let diagram = read("flowchart LR\n  A --> B\n  B -.- C\n  C <==> D").unwrap();

        let edges: Vec<(LineKind, Head, Head)> = diagram.edges.iter().map(|edge| (edge.kind, edge.start, edge.end)).collect();
        assert_eq!(
            edges,
            [
                (LineKind::Light, Head::None, Head::Arrow),
                (LineKind::Dashed, Head::None, Head::None),
                (LineKind::Heavy, Head::Arrow, Head::Arrow)
            ]
        );
    }

    fn ids(diagram: &Diagram) -> Vec<&str> {
        diagram.nodes.iter().map(|node| node.id.as_str()).collect()
    }

    #[test]
    fn an_invisible_link_keeps_both_nodes_and_draws_no_edge() {
        let diagram = read("flowchart LR\n  A ~~~ B").unwrap();

        assert_eq!(ids(&diagram), ["A", "B"]);
        assert!(diagram.edges.is_empty());
    }

    #[test]
    fn invisible_links_in_a_chain_keep_every_node_and_every_other_edge() {
        let diagram = read("flowchart LR\n  A ~~~ B[Bee] ~~~ C --> D ~~~ E").unwrap();

        assert_eq!(ids(&diagram), ["A", "B", "C", "D", "E"]);
        assert_eq!(node(&diagram, "B").label.lines, ["Bee"]);
        assert_eq!(diagram.edges.iter().map(|edge| (diagram.name(edge.from), diagram.name(edge.to))).collect::<Vec<_>>(), [("C", "D")]);
    }

    #[test]
    fn a_header_without_a_direction_is_not_a_node() {
        let diagram = read("flowchart\n  A --> B").unwrap();

        assert_eq!(ids(&diagram), ["A", "B"]);
    }

    #[test]
    fn tildes_inside_a_label_or_the_front_matter_are_not_a_link() {
        let source = "---\ntitle: a ~~~ b\n---\nflowchart LR\n  A[\"x ~~~ y\"] --> B";

        let diagram = read(source).unwrap();

        assert_eq!(node(&diagram, "A").label.lines, ["x ~~~ y"]);
        assert_eq!(diagram.edges.len(), 1);
    }

    #[test]
    fn an_attribute_block_gives_its_node_a_shape_and_a_label() {
        let diagram = read("flowchart LR\n  A@{ shape: lean-r, label: \"In\" } --> B@{ shape: dbl-circ }").unwrap();

        assert_eq!(ids(&diagram), ["A", "B"]);
        assert_eq!(
            (node(&diagram, "A").figure, node(&diagram, "A").label.lines.as_slice()),
            (Figure::Shape(Shape::LeanRight), ["In".to_owned()].as_slice())
        );
        assert_eq!(node(&diagram, "B").figure, Figure::Shape(Shape::DoubleCircle));
    }

    #[test]
    fn an_invisible_link_is_kept_between_its_ends() {
        let diagram = read("flowchart LR\n  A ~~~ B --> C").unwrap();

        assert_eq!(diagram.invisible, [Invisible { from: End::Node(0), to: End::Node(1), sides: None }]);
    }

    #[test]
    fn nodes_know_the_order_the_source_names_them_in() {
        let diagram = read("flowchart LR\n  Z --> A --> M").unwrap();

        assert_eq!(diagram.nodes.iter().map(|node| (node.id.as_str(), node.order)).collect::<Vec<_>>(), [("Z", 0), ("A", 1), ("M", 2)]);
    }

    #[test]
    fn turning_upright_changes_only_the_flows_going_sideways() {
        let source = "flowchart LR\n  subgraph Up\n    direction BT\n    A --> B\n  end\n  subgraph Side\n    C --> D\n  end";

        let turned = read(source).unwrap().turned_upright();

        assert_eq!(turned.flow, Direction::Down);
        assert_eq!(turned.groups.iter().map(|group| group.flow).collect::<Vec<_>>(), [Direction::Up, Direction::Down]);
    }

    #[test]
    fn turning_upright_makes_a_flow_going_left_go_up() {
        let source = "flowchart RL\n  subgraph Back\n    direction RL\n    A --> B\n  end";

        let turned = read(source).unwrap().turned_upright();

        assert_eq!(turned.flow, Direction::Up);
        assert_eq!(turned.groups[0].flow, Direction::Up);
    }

    #[test]
    fn a_subgraph_whose_id_an_edge_names_inside_another_moves_into_it_as_mermaid_draws_it() {
        let diagram = read("flowchart TB\n  subgraph B\n    C\n  end\n  subgraph A\n    D --> B\n  end").unwrap();

        let parents: Vec<(&str, Option<usize>)> = diagram.groups.iter().map(|group| (group.id.as_str(), group.parent)).collect();
        assert_eq!(parents, [("B", Some(1)), ("A", None)]);
    }

    #[test]
    fn of_two_subgraphs_holding_each_other_the_last_closed_holds_the_other() {
        let diagram = read("flowchart TD\n  subgraph A\n    B\n    x\n  end\n  subgraph B\n    A\n    y\n  end").unwrap();

        let parents: Vec<(&str, Option<usize>)> = diagram.groups.iter().map(|group| (group.id.as_str(), group.parent)).collect();
        assert_eq!(parents, [("A", Some(1)), ("B", None)]);
        assert_eq!((node(&diagram, "x").group, node(&diagram, "y").group), (Some(0), Some(1)));
    }

    #[test]
    fn a_double_circle_and_a_circle_keep_their_shapes() {
        let diagram = read("flowchart LR\n  A(((one))) --> B((two)) --o C --x D").unwrap();

        assert_eq!(
            (node(&diagram, "A").figure, node(&diagram, "B").figure),
            (Figure::Shape(Shape::DoubleCircle), Figure::Shape(Shape::Circle))
        );
        assert_eq!(diagram.edges.iter().map(|edge| edge.end).collect::<Vec<_>>(), [Head::Arrow, Head::None, Head::None]);
    }

    #[test]
    fn entities_in_labels_are_shown_as_their_characters() {
        let diagram = read("flowchart LR\n  A[\"#quot;hi#quot; &amp; #35;1\"] -- &lt;go&gt; --> B").unwrap();

        assert_eq!(node(&diagram, "A").label.lines, ["\"hi\" & #1"]);
        assert_eq!(diagram.edges[0].label.as_ref().map(|label| label.lines.clone()), Some(vec!["<go>".to_owned()]));
    }

    #[test]
    fn tags_are_left_out_everywhere_and_markdown_only_in_a_markdown_string() {
        let source = "flowchart LR\n  subgraph S[\"<i>sub</i>\"]\n    A[\"<b>Storage</b> **Admin**\"] -- \"<b>go</b>\" --> B[\"`**md** *it*`\"]\n  end";

        let diagram = read(source).unwrap();

        assert_eq!(
            (node(&diagram, "A").label.lines[0].as_str(), node(&diagram, "B").label.lines[0].as_str()),
            ("Storage **Admin**", "md it")
        );
        assert_eq!(
            (diagram.edges[0].label.as_ref().map(|label| label.lines[0].as_str()), diagram.groups[0].title.lines[0].as_str()),
            (Some("go"), "sub")
        );
    }

    #[test]
    fn a_nodes_style_beats_its_classes_which_beat_the_default_class() {
        let source = "flowchart LR\n  A:::hot --> B\n  classDef default stroke:#000,fill:#fff\n  classDef hot stroke:#f00,color:#0f0\n  style A color:#00f";

        let diagram = read(source).unwrap();

        let (black, white) = (Rgb::new(0, 0, 0), Rgb::new(255, 255, 255));
        let a = Style { stroke: Some(Rgb::new(255, 0, 0)), colour: Some(Rgb::new(0, 0, 255)), fill: Some(white), line: None };
        assert_eq!(
            (node(&diagram, "A").style, node(&diagram, "B").style),
            (a, Style { stroke: Some(black), fill: Some(white), ..Style::default() })
        );
    }

    #[test]
    fn a_default_link_style_colours_every_edge_under_its_own_link_style() {
        let diagram = read("flowchart LR\n  A --> B --> C\n  linkStyle default stroke:#0f0\n  linkStyle 1 color:#f00").unwrap();

        let (green, red) = (Some(Rgb::new(0, 255, 0)), Some(Rgb::new(255, 0, 0)));
        assert_eq!(diagram.edges[0].style, Style { stroke: green, ..Style::default() });
        assert_eq!(diagram.edges[1].style, Style { stroke: green, colour: red, ..Style::default() });
    }

    #[test]
    fn text_without_a_diagram_header_is_invalid() {
        assert!(matches!(read("not a diagram"), Err(Error::Invalid { .. })));
    }
}
