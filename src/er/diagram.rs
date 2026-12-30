//! The ER diagram as the parser reads it, turned into the graph drawn: entities as tables, subgraphs as groups,
//! relationships as edges ending on crow's feet.

use std::collections::HashMap;

use vt_canvas::{Direction, LineKind, Shape, Tip};

use super::parse::{self, Attribute, Cardinality, Entity, ErDiagram, Limits, Relationship};
use crate::error::Error;
use crate::graph::containment::{Listing, holders};
use crate::graph::diagram::{Diagram, Edge, End, Figure, Group, GroupKind, Head, Layout, Node};
use crate::label::{Label, Wrap};
use crate::markup::Markup;
use crate::settings::{LongWords, Styles};
use crate::source::{Prepared, direction, entity};
use crate::style::Style;

/// An ER diagram's labels read both tags and Markdown, as mermaid draws them.
const MARKUP: Markup = Markup::TagsAndMarkdown;

/// Reads `prepared`, refusing anything but an ER diagram within the limits `render` draws, its styles drawn or not as
/// `styles` says.
pub(crate) fn read(prepared: &Prepared, styles: Styles) -> Result<Diagram, Error> {
    Ok(graph(&parse::read(prepared, Limits::DRAWN)?, styles))
}

/// An entity named like a subgraph is that subgraph, as mermaid draws it; [`holders`] says
/// which subgraph a subgraph or an entity belongs to.
fn graph(diagram: &ErDiagram, styles: Styles) -> Diagram {
    let flow = diagram.direction.flow();
    let group_index: HashMap<&str, usize> =
        diagram.subgraphs.iter().enumerate().map(|(index, subgraph)| (subgraph.id.as_str(), index)).collect();
    let listings: Vec<Listing<'_>> =
        diagram.subgraphs.iter().map(|subgraph| Listing { id: &subgraph.id, members: &subgraph.nodes }).collect();
    let holder_of = holders(&listings);
    let groups = groups(diagram, &holder_of, flow, styles);
    let nodes: Vec<Node> = diagram
        .entities
        .iter()
        .filter(|entity| !group_index.contains_key(entity.name.as_str()))
        .enumerate()
        .map(|(order, entity)| {
            let style = styles.drawn(|| diagram.entity_style(entity));
            Node { order, style, ..table(entity, holder_of.get(entity.name.as_str()).copied()) }
        })
        .collect();
    let by_name: HashMap<&str, usize> = nodes.iter().enumerate().map(|(index, node)| (node.id.as_str(), index)).collect();
    let named =
        |name: &str| by_name.get(name).map(|&node| End::Node(node)).or_else(|| group_index.get(name).map(|&group| End::Group(group)));
    let by_id: HashMap<&str, End> = diagram.entities.iter().filter_map(|entity| Some((entity.id.as_str(), named(&entity.name)?))).collect();
    let end = |id: &str| by_id.get(id).copied().or_else(|| named(id));
    let edges = diagram
        .relationships
        .iter()
        .filter_map(|relationship| Some(edge(relationship, end(&relationship.from)?, end(&relationship.to)?)))
        .collect();
    Diagram { nodes, groups, edges, invisible: Vec::new(), flow, wrap: Wrap::wide(LongWords::Break), layout: Layout::Layered, title: None }
}

/// Each subgraph framed with its title.
fn groups(diagram: &ErDiagram, holder_of: &HashMap<&str, usize>, flow: Direction, styles: Styles) -> Vec<Group> {
    let parents: Vec<Option<usize>> = diagram.subgraphs.iter().map(|subgraph| holder_of.get(subgraph.id.as_str()).copied()).collect();
    let flows = flows(diagram, &parents, flow);
    diagram
        .subgraphs
        .iter()
        .zip(parents.iter().zip(&flows))
        .map(|(subgraph, (&parent, &flow))| Group {
            id: subgraph.id.clone(),
            title: Label::single_line(&entity::decoded(&subgraph.title), MARKUP),
            parent,
            flow,
            kind: GroupKind::Framed,
            style: styles.drawn(|| diagram.subgraph_style(subgraph)),
        })
        .collect()
}

/// A subgraph flows its own way, else its parent's.
fn flows(diagram: &ErDiagram, parents: &[Option<usize>], flow: Direction) -> Vec<Direction> {
    (0..diagram.subgraphs.len())
        .map(|start| {
            let mut chain = std::iter::successors(Some(start), |&index| parents[index]);
            chain.find_map(|index| diagram.subgraphs[index].direction.map(direction::Direction::flow)).unwrap_or(flow)
        })
        .collect()
}

/// A table: its alias, else its name, over one row per attribute, its type, name, keys and comment each in a column.
fn table(entity: &Entity, group: Option<usize>) -> Node {
    let text = entity::decoded(if entity.alias.is_empty() { &entity.name } else { &entity.alias });
    let rows = rows(&entity.attributes);
    let compartments = if rows.is_empty() { Vec::new() } else { vec![rows] };
    Node {
        id: entity.name.clone(),
        label: Label::wrapped(&text, MARKUP),
        markup: MARKUP,
        text,
        compartments,
        figure: Figure::Shape(Shape::Rectangle),
        group,
        order: 0,
        style: Style::default(),
        url: None,
    }
}

/// The attributes' columns, each as wide as its widest cell and [`GAP`] apart; a column no attribute fills is left
/// out, and comments wrap at spaces onto rows of their own so a row stays within [`ROW_COLUMNS`] while they keep
/// [`COMMENT_COLUMNS`].
fn rows(attributes: &[Attribute]) -> Label {
    let cells: Vec<[String; 4]> = attributes
        .iter()
        .map(|attribute| {
            [&attribute.kind, &attribute.name, &attribute.keys.join(","), &attribute.comment].map(|cell| entity::decoded(cell))
        })
        .collect();
    let shown = |cell: &str| vt_canvas::text_width(&MARKUP.read(cell).text);
    let widths: [usize; 4] = std::array::from_fn(|column| cells.iter().map(|row| shown(&row[column])).max().unwrap_or(0));
    let before_comments: usize = widths[..3].iter().filter(|&&width| width > 0).map(|width| width + GAP.len()).sum();
    let comment_columns = ROW_COLUMNS.saturating_sub(before_comments).max(COMMENT_COLUMNS).min(widths[3]);
    let widths = [widths[0], widths[1], widths[2], comment_columns];
    Label::stacked(cells.iter().map(|row| table_rows(row, widths)))
}

/// Columns between two of an attribute's cells.
const GAP: &str = "  ";
/// Columns a row of attributes keeps within, comments wrapping to fit.
const ROW_COLUMNS: usize = 60;
/// Columns a comment keeps however wide the cells before it.
const COMMENT_COLUMNS: usize = 12;

/// One attribute's cells padded to their columns, its comment wrapped over as many rows as it takes.
fn table_rows(row: &[String; 4], widths: [usize; 4]) -> Label {
    let comment = Label::wrapped_as(&row[3], MARKUP, Wrap::to(widths[3].max(1), LongWords::Break).tight());
    let cells = [Label::as_written(&row[0], MARKUP), Label::as_written(&row[1], MARKUP), Label::as_written(&row[2], MARKUP), comment];
    let (columns, widths): (Vec<Label>, Vec<usize>) = cells.into_iter().zip(widths).filter(|&(_, width)| width > 0).unzip();
    Label::beside(&columns, &widths, GAP)
}

/// Identifying is solid, non-identifying dashed; each end draws the crow's foot of its cardinality, the role on the
/// line.
fn edge(relationship: &Relationship, from: End, to: End) -> Edge {
    Edge {
        label: Label::on_edge(&entity::decoded(&relationship.role), MARKUP),
        kind: if relationship.identifying { LineKind::Light } else { LineKind::Dashed },
        start: crow(relationship.from_cardinality),
        end: crow(relationship.to_cardinality),
        ..Edge::between(from, to)
    }
}

/// A crow's foot, from the entity outwards: its most, a bar for one or a fork for many, then its least, a ring for
/// zero or a bar for one; mermaid draws no mark for the parent of a generalisation.
fn crow(cardinality: Cardinality) -> Head {
    match cardinality {
        Cardinality::OnlyOne => Head::Tips(&[Tip::Bar, Tip::Bar]),
        Cardinality::ZeroOrOne => Head::Tips(&[Tip::Bar, Tip::Ring]),
        Cardinality::OneOrMore => Head::Tips(&[Tip::Fork, Tip::Bar]),
        Cardinality::ZeroOrMore => Head::Tips(&[Tip::Fork, Tip::Ring]),
        Cardinality::MdParent => Head::None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Rgb;
    use crate::er::read_source as read;

    fn node<'a>(diagram: &'a Diagram, id: &str) -> &'a Node {
        diagram.nodes.iter().find(|node| node.id == id).unwrap()
    }

    #[test]
    fn an_alias_an_attribute_and_a_role_read_tags_and_markdown() {
        let source = "erDiagram\n  A[\"<b>a</b> **b**\"] {\n    *int* __id__ \"<i>c</i> *d*\"\n  }\n  A ||--o{ B : \"<em>e</em> __f__\"";

        let diagram = read(source).unwrap();

        assert_eq!(
            (node(&diagram, "A").label.lines.as_slice(), node(&diagram, "A").compartments[0].lines.as_slice()),
            (["a b".to_owned()].as_slice(), ["int  id  c d".to_owned()].as_slice())
        );
        assert_eq!(diagram.edges[0].label.as_ref().map(|label| label.lines[0].as_str()), Some("e f"));
    }

    #[test]
    fn an_entity_is_a_table_of_its_attributes_columns_aligned() {
        let source = "erDiagram\n  CUSTOMER[Customer] {\n    string name PK \"full name\"\n    int age\n    string email UK\n  }";

        let diagram = read(source).unwrap();

        let customer = node(&diagram, "CUSTOMER");
        assert_eq!(customer.label.lines, ["Customer"]);
        assert_eq!(customer.compartments[0].lines, ["string  name   PK  full name", "int     age", "string  email  UK"]);
    }

    #[test]
    fn an_entity_and_a_subgraph_are_drawn_in_their_classes_under_their_own_style() {
        let source = "erDiagram\n  subgraph S\n    A:::hot,cold\n  end\n  classDef cold fill:#00f\n  classDef hot fill:#f00,stroke:#f00\n  classDef default color:#fff\n  class S hot\n  style A,S stroke:#0f0";
        let styled = |styles| {
            let diagram = super::read(&crate::source::prepare(source), styles).unwrap();
            (diagram.nodes[0].style, diagram.groups[0].style)
        };

        let (red, green, blue, white) = (Rgb::new(255, 0, 0), Rgb::new(0, 255, 0), Rgb::new(0, 0, 255), Rgb::new(255, 255, 255));
        let entity = Style { fill: Some(blue), stroke: Some(green), colour: Some(white), line: None };
        assert_eq!(styled(Styles::Drawn), (entity, Style { fill: Some(red), stroke: Some(green), ..Style::default() }));
        assert_eq!(styled(Styles::Ignored), (Style::default(), Style::default()));
    }

    #[test]
    fn a_long_comment_wraps_onto_rows_of_its_own() {
        let source =
            "erDiagram\n  PERSON {\n    string(99) firstName \"Only 99 characters are allowed in a first name here\"\n    int age PK\n  }";

        let diagram = read(source).unwrap();

        assert_eq!(
            node(&diagram, "PERSON").compartments[0].lines,
            [
                "string(99)  firstName      Only 99 characters are allowed in",
                "                           a first name here",
                "int         age        PK"
            ]
        );
    }

    #[test]
    fn each_cardinality_draws_its_crow_s_foot_and_a_non_identifying_line_is_dashed() {
        let diagram = read("erDiagram\n  A ||--o{ B : has\n  B |o..|{ C : may").unwrap();

        let ends: Vec<(Head, LineKind, Head)> = diagram.edges.iter().map(|edge| (edge.start, edge.kind, edge.end)).collect();
        assert_eq!(
            ends,
            [
                (Head::Tips(&[Tip::Bar, Tip::Bar]), LineKind::Light, Head::Tips(&[Tip::Fork, Tip::Ring])),
                (Head::Tips(&[Tip::Bar, Tip::Ring]), LineKind::Dashed, Head::Tips(&[Tip::Fork, Tip::Bar])),
            ]
        );
        assert_eq!(diagram.edges[0].label.as_ref().map(|label| label.lines.clone()), Some(vec!["has".to_owned()]));
    }

    #[test]
    fn a_subgraph_is_a_group_holding_its_entities_and_a_relationship_may_end_on_it() {
        let diagram = read("erDiagram\n  subgraph Sales [Sales area]\n    ORDER\n  end\n  CUSTOMER ||--o{ Sales : buys").unwrap();

        assert_eq!((diagram.groups[0].id.as_str(), diagram.groups[0].title.lines[0].as_str()), ("Sales", "Sales area"));
        assert_eq!(node(&diagram, "ORDER").group, Some(0));
        assert_eq!(diagram.edges[0].to, End::Group(0));
    }

    #[test]
    fn a_subgraph_never_goes_into_itself_or_one_it_holds_and_the_last_closed_holds_the_other() {
        let parents = |source: &str| read(source).unwrap().groups.iter().map(|group| (group.id.clone(), group.parent)).collect::<Vec<_>>();
        let named = |id: &str, parent| (id.to_owned(), parent);

        assert_eq!(parents("erDiagram\n  subgraph A\n    A ||--o{ B : has\n  end"), [named("A", None)]);
        assert_eq!(parents("erDiagram\n  subgraph A\n    subgraph B\n      A\n    end\n  end"), [named("B", Some(1)), named("A", None)]);
        assert_eq!(
            parents("erDiagram\n  subgraph C\n    D\n    E\n  end\n  subgraph D\n    C\n  end"),
            [named("C", Some(1)), named("D", None)]
        );
    }

    /// Found by fuzzing: subgraphs sharing an id held each other, so none was placed and its frame overflowed.
    #[test]
    fn subgraphs_named_alike_never_hold_each_other() {
        let source = "erDiagram\n   TOP\n tion LR\n    subgraph TOP\n  n LR\n    subgraph TOP\n tion LR\n        end\n    e     subgraph B3    \ndirection LR\n    subgraph TOP\n tion LR\n    subgraph TOP\n   directio    \n        end\n  \n        end\n    end\nn LR\n    subgraph TOP\n tion \n     z  end\n    e     subgraph B1    \n      subgraphLR\n    subgrLR\n        end\n    e     subgraph B2   \n         end\n    end\nNia";

        let diagram = read(source).unwrap();

        let parents = diagram.groups.iter().map(|group| group.parent).collect::<Vec<_>>();
        assert!(crate::graph::render(&diagram, crate::settings::Settings::new(100)).is_ok(), "{parents:?}");
    }
}
