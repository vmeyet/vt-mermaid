//! The block diagram as the parser reads it, turned into the graph drawn: blocks as nodes, composites as framed
//! groups, edges as edges, and the grid each container fills.

use std::collections::HashMap;

use vt_canvas::{Direction, LineKind, Shape, Tip};

use super::layout;
use super::parse::{self, Block, BlockDiagram, Limits, Stroke};
use crate::error::Error;
use crate::graph::Placed;
use crate::graph::diagram::{Diagram, Edge, End, Figure, Group, GroupKind, Head, Layout, Node, Ways};
use crate::label::{Label, Wrap};
use crate::markup::Markup;
use crate::settings::{LongWords, Styles};
use crate::source::Prepared;
use crate::source::entity;
use crate::style::Style;

/// Reads `prepared`, refusing anything but a block diagram within the limits `render` draws, its styles drawn or not as
/// `styles` says.
pub(crate) fn read(prepared: &Prepared, styles: Styles) -> Result<Placed, Error> {
    let (diagram, grid) = graph(&parse::read(prepared, Limits::DRAWN)?, styles);
    Ok(Placed { diagram, place: Box::new(move |diagram, fit| layout::place(&grid, diagram, fit)) })
}

/// The graph drawn and the grid its blocks fill; an edge naming a block not drawn, as one a `class` hid, is left out.
pub(super) fn graph(diagram: &BlockDiagram, styles: Styles) -> (Diagram, Grid) {
    let style_of = |block: &Block| styles.drawn(|| diagram.style(block));
    let built = container(diagram.columns, &diagram.blocks, None, Taken::default(), &style_of);
    let ends: HashMap<&str, End> = built
        .nodes
        .iter()
        .enumerate()
        .map(|(index, node)| (node.id.as_str(), End::Node(index)))
        .chain(built.groups.iter().enumerate().map(|(index, group)| (group.id.as_str(), End::Group(index))))
        .collect();
    let edges = diagram
        .edges
        .iter()
        .filter_map(|written| Some(edge(*ends.get(written.from.as_str())?, *ends.get(written.to.as_str())?, written)))
        .collect();
    let drawn = Diagram {
        nodes: built.nodes,
        groups: built.groups,
        edges,
        invisible: Vec::new(),
        flow: Direction::Down,
        wrap: Wrap::wide(LongWords::Break),
        layout: Layout::Placed,
        title: None,
    };
    (drawn, built.grid)
}

/// The blocks a container holds, in the order they fill its grid.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Grid {
    /// Columns of the grid; none puts every block on one row, as does 0.
    pub(super) columns: Option<usize>,
    pub(super) cells: Vec<Cell>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Cell {
    /// Columns it spans, as written.
    pub(super) width: usize,
    pub(super) content: Content,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum Content {
    Node(usize),
    /// A composite: a group and the grid it frames.
    Group {
        index: usize,
        grid: Grid,
    },
    /// A column left empty.
    Space,
}

/// Nodes and groups made before a container's, so its own are numbered after them.
#[derive(Debug, Clone, Copy, Default)]
struct Taken {
    nodes: usize,
    groups: usize,
}

/// A container's grid, and the nodes and groups it holds at any depth, in the order the source names them.
#[derive(Debug)]
struct Built {
    grid: Grid,
    nodes: Vec<Node>,
    groups: Vec<Group>,
}

fn container(columns: Option<usize>, blocks: &[Block], parent: Option<usize>, taken: Taken, style_of: &impl Fn(&Block) -> Style) -> Built {
    let mut built = Built { grid: Grid { columns, cells: Vec::new() }, nodes: Vec::new(), groups: Vec::new() };
    for block in blocks {
        let here = Taken { nodes: taken.nodes + built.nodes.len(), groups: taken.groups + built.groups.len() };
        let content = match block.shape {
            parse::Shape::Space => Content::Space,
            parse::Shape::Composite => {
                built.groups.push(Group { style: style_of(block), ..frame(block, parent) });
                let after = Taken { groups: here.groups + 1, ..here };
                let inner = container(block.columns, &block.children, Some(here.groups), after, style_of);
                built.nodes.extend(inner.nodes);
                built.groups.extend(inner.groups);
                Content::Group { index: here.groups, grid: inner.grid }
            }
            _ => {
                built.nodes.push(Node { style: style_of(block), ..node(block, parent, here.nodes) });
                Content::Node(here.nodes)
            }
        };
        built.grid.cells.push(Cell { width: block.width, content });
    }
    built
}

fn node(block: &Block, group: Option<usize>, order: usize) -> Node {
    let text = entity::decoded(&block.label);
    Node {
        id: block.id.clone(),
        label: Label::wrapped(&text, Markup::Tags),
        text,
        markup: Markup::Tags,
        compartments: Vec::new(),
        figure: figure(block),
        group,
        order,
        style: Style::default(),
        url: None,
    }
}

fn frame(block: &Block, parent: Option<usize>) -> Group {
    Group {
        id: block.id.clone(),
        title: Label::single_line(&entity::decoded(&block.label), Markup::Tags),
        parent,
        flow: Direction::Down,
        kind: GroupKind::Framed,
        style: Style::default(),
    }
}

/// Each of mermaid's block shapes drawn as the closest vt-canvas shape; a block arrow as a box pointing its ways.
fn figure(block: &Block) -> Figure {
    match block.shape {
        parse::Shape::BlockArrow => Figure::Pointing(ways(&block.directions)),
        shape => Figure::Shape(closest(shape)),
    }
}

fn closest(shape: parse::Shape) -> Shape {
    match shape {
        parse::Shape::Round => Shape::RoundedRectangle,
        parse::Shape::Circle => Shape::Circle,
        parse::Shape::DoubleCircle => Shape::DoubleCircle,
        parse::Shape::RectLeftInvArrow => Shape::Asymmetric,
        parse::Shape::Diamond => Shape::Diamond,
        parse::Shape::Hexagon => Shape::Hexagon,
        parse::Shape::Stadium => Shape::Stadium,
        parse::Shape::Subroutine => Shape::Subroutine,
        parse::Shape::Cylinder => Shape::Cylinder,
        parse::Shape::LeanRight => Shape::LeanRight,
        parse::Shape::LeanLeft => Shape::LeanLeft,
        parse::Shape::Trapezoid => Shape::Trapezoid,
        parse::Shape::InvTrapezoid => Shape::InvertedTrapezoid,
        parse::Shape::Plain | parse::Shape::Square | parse::Shape::Composite | parse::Shape::Space | parse::Shape::BlockArrow => {
            Shape::Rectangle
        }
    }
}

/// The sides a block arrow points out of: `x` both ways across, `y` both ways up and down.
fn ways(directions: &[parse::Direction]) -> Ways {
    use parse::Direction::{Down, Left, Right, Up, X, Y};
    let points = |sides: [parse::Direction; 2]| directions.iter().any(|direction| sides.contains(direction));
    Ways { up: points([Up, Y]), right: points([Right, X]), down: points([Down, Y]), left: points([Left, X]) }
}

fn edge(from: End, to: End, edge: &parse::Edge) -> Edge {
    Edge {
        label: Label::on_edge(&entity::decoded(&edge.label), Markup::Tags),
        kind: match edge.arrow.stroke {
            Stroke::Normal => LineKind::Light,
            Stroke::Thick => LineKind::Heavy,
            Stroke::Dotted => LineKind::Dashed,
        },
        start: head(edge.arrow.start),
        end: head(edge.arrow.end),
        ..Edge::between(from, to)
    }
}

/// A point draws an arrow, a cross `╳` and a circle `o` on the cell next to the block.
fn head(head: Option<parse::Head>) -> Head {
    match head {
        None => Head::None,
        Some(parse::Head::Point) => Head::Arrow,
        Some(parse::Head::Cross) => Head::Tips(&[Tip::Cross]),
        Some(parse::Head::Circle) => Head::Tips(&[Tip::Ring]),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Rgb;

    fn read(source: &str) -> (Diagram, Grid) {
        graph(&parse::parse(source, Limits::DRAWN).unwrap(), Styles::Drawn)
    }

    #[test]
    fn composites_are_framed_groups_holding_their_blocks_and_spaces_are_no_nodes() {
        let (diagram, grid) = read("block\n  a space\n  block:outer[\"Outer\"]\n    block\n      b\n    end\n  end");

        let ids: Vec<&str> = diagram.nodes.iter().map(|node| node.id.as_str()).collect();
        let parents: Vec<Option<usize>> = diagram.groups.iter().map(|group| group.parent).collect();
        assert_eq!((ids, diagram.nodes[1].group), (vec!["a", "b"], Some(1)));
        assert_eq!((parents, diagram.groups[0].title.lines[0].as_str()), (vec![None, Some(0)], "Outer"));
        assert_eq!(grid.cells[1], Cell { width: 1, content: Content::Space });
    }

    #[test]
    fn each_end_draws_its_head_and_the_stroke_its_line() {
        let (diagram, _) = read("block\n  a --> b\n  a --o c\n  a <==> d\n  a --x e\n  a -.- f");

        let drawn: Vec<(Head, LineKind, Head)> = diagram.edges.iter().map(|edge| (edge.start, edge.kind, edge.end)).collect();
        assert_eq!(
            drawn,
            [
                (Head::None, LineKind::Light, Head::Arrow),
                (Head::None, LineKind::Light, Head::Tips(&[Tip::Ring])),
                (Head::Arrow, LineKind::Heavy, Head::Arrow),
                (Head::None, LineKind::Light, Head::Tips(&[Tip::Cross])),
                (Head::None, LineKind::Dashed, Head::None),
            ]
        );
    }

    #[test]
    fn an_edge_may_end_on_a_composite_and_one_naming_a_block_not_drawn_is_left_out() {
        let (diagram, _) = read("block\n  class hidden blue\n  a\n  block:g\n    b\n  end\n  a --> g\n  a --> hidden");

        let ends: Vec<(End, End)> = diagram.edges.iter().map(|edge| (edge.from, edge.to)).collect();
        assert_eq!(ends, [(End::Node(0), End::Group(0))]);
    }

    #[test]
    fn a_block_arrow_points_out_of_the_sides_its_directions_name_x_across_and_y_up_and_down() {
        let (diagram, _) = read("block\n  a<[\"a\"]>(right)\n  b<[\"b\"]>(x)\n  c<[\"c\"]>(y)\n  d<[\"d\"]>(x, down)");

        let ways: Vec<Ways> =
            diagram.nodes.iter().map(|node| if let Figure::Pointing(ways) = node.figure { ways } else { Ways::default() }).collect();
        assert_eq!(
            ways,
            [
                Ways { right: true, ..Ways::default() },
                Ways { right: true, left: true, ..Ways::default() },
                Ways { up: true, down: true, ..Ways::default() },
                Ways { right: true, down: true, left: true, ..Ways::default() },
            ]
        );
    }

    #[test]
    fn a_label_shows_the_characters_its_entities_name() {
        let (diagram, _) = read("block\n  a[\"Fish &amp; chips\"] -- \"R&amp;D\" --> b");

        assert_eq!(diagram.nodes[0].label.lines, ["Fish & chips"]);
        assert_eq!(diagram.edges[0].label.as_ref().map(|label| label.lines[0].as_str()), Some("R&D"));
    }

    #[test]
    fn a_block_and_a_composite_are_drawn_in_their_styles_unless_they_are_ignored() {
        let source = "block\n  block:g\n    a\n  end\n  classDef hot fill:#f00\n  class a hot\n  style g stroke:#00f";
        let styled = |styles| {
            let (diagram, _) = graph(&parse::parse(source, Limits::DRAWN).unwrap(), styles);
            (diagram.nodes[0].style, diagram.groups[0].style)
        };

        let (red, blue) = (Some(Rgb::new(255, 0, 0)), Some(Rgb::new(0, 0, 255)));
        assert_eq!(styled(Styles::Drawn), (Style { fill: red, ..Style::default() }, Style { stroke: blue, ..Style::default() }));
        assert_eq!(styled(Styles::Ignored), (Style::default(), Style::default()));
    }

    #[test]
    fn a_label_reads_tags_and_shows_markdown_as_written() {
        let (diagram, _) = read("block\n  a[\"<b>a</b> **b**\"] -- \"<i>c</i>\" --> b");

        assert_eq!(diagram.nodes[0].label.lines, ["a **b**"]);
        assert_eq!(diagram.edges[0].label.as_ref().map(|label| label.lines[0].as_str()), Some("c"));
    }
}
