//! The requirement diagram as the parser reads it, turned into the graph drawn: requirements and elements as boxes, their
//! fields under their type and name, relations as edges naming their type.

use std::collections::{HashMap, HashSet};

use vt_canvas::{Direction, LineKind, Shape, Tip};

use super::parse::{self, Element, Limits, Relation, RelationType, Requirement, RequirementDiagram, RiskLevel, VerifyType};
use crate::error::Error;
use crate::graph::diagram::{Diagram, Edge, End, Figure, Head, Layout, Node};
use crate::label::{Label, Wrap};
use crate::markup::Markup;
use crate::settings::{LongWords, Styles};
use crate::source::{Prepared, entity};
use crate::style::Style;

/// A box's texts read both tags and Markdown, as mermaid draws them.
const MARKUP: Markup = Markup::TagsAndMarkdown;

/// Reads `prepared`, refusing anything but a requirement diagram within the limits `render` draws, its styles drawn or
/// not as `styles` says.
pub(crate) fn read(prepared: &Prepared, styles: Styles) -> Result<Diagram, Error> {
    let title = prepared.title.as_deref().and_then(|title| Label::on_edge(&entity::decoded(title), Markup::None));
    Ok(graph(&parse::read(prepared, Limits::DRAWN)?, title, styles))
}

/// Requirements first, then elements, each in the order written. Mermaid draws one box per name, so an element replaces
/// the requirement it shares its name with, and a relation to a name nothing has is left out.
fn graph(diagram: &RequirementDiagram, title: Option<Label>, styles: Styles) -> Diagram {
    let style = |styling| styles.drawn(|| diagram.style(styling));
    let element_names: HashSet<&str> = diagram.elements.iter().map(|element| element.name.as_str()).collect();
    let requirements = diagram
        .requirements
        .iter()
        .filter(|requirement| !element_names.contains(requirement.name.as_str()))
        .map(|requirement| requirement_node(requirement, style(&requirement.styling)));
    let elements = diagram.elements.iter().map(|element| element_node(element, style(&element.styling)));
    let nodes: Vec<Node> = requirements.chain(elements).enumerate().map(|(order, node)| Node { order, ..node }).collect();
    let index: HashMap<&str, usize> = nodes.iter().enumerate().map(|(position, node)| (node.id.as_str(), position)).collect();
    let end = |name: &str| index.get(name).copied().map(End::Node);
    let edges = diagram.relations.iter().filter_map(|relation| Some(edge(relation, end(&relation.from)?, end(&relation.to)?))).collect();
    Diagram {
        nodes,
        groups: Vec::new(),
        edges,
        invisible: Vec::new(),
        flow: direction(diagram.direction),
        wrap: Wrap::wide(LongWords::Break),
        layout: Layout::Layered,
        title,
    }
}

fn requirement_node(requirement: &Requirement, style: Style) -> Node {
    let fields = [
        ("ID", requirement.id.as_deref()),
        ("Text", requirement.text.as_deref()),
        ("Risk", requirement.risk.map(RiskLevel::name)),
        ("Verification", requirement.verify_method.map(VerifyType::name)),
    ];
    node(&requirement.name, requirement.requirement_type.name(), &fields, style)
}

fn element_node(element: &Element, style: Style) -> Node {
    let fields = [("Type", element.element_type.as_deref()), ("Doc Ref", element.doc_ref.as_deref())];
    node(&element.name, "Element", &fields, style)
}

/// A box: its type over its name, then the fields the source sets, each on lines of its own under a rule.
fn node(name: &str, type_name: &str, fields: &[(&str, Option<&str>)], style: Style) -> Node {
    let text = format!("<<{type_name}>><br>{}", entity::decoded(name));
    let written = fields.iter().filter_map(|(field, value)| Some(format!("{field}: {}", entity::decoded((*value)?))));
    let compartment = Label::stacked(written.map(|field| Label::wrapped(&field, MARKUP)));
    Node {
        id: name.to_owned(),
        label: Label::wrapped(&text, MARKUP),
        text,
        markup: MARKUP,
        compartments: if compartment.is_empty() { Vec::new() } else { vec![compartment] },
        figure: Figure::Shape(Shape::Rectangle),
        group: None,
        order: 0,
        style,
        url: None,
    }
}

/// `contains` is a solid line with a crossed ring at what contains, as mermaid draws; any other relation is dashed and
/// points at its target.
fn edge(relation: &Relation, from: End, to: End) -> Edge {
    let (kind, start, end) = match relation.relation_type {
        RelationType::Contains => (LineKind::Light, Head::Tips(&[Tip::CrossedRing]), Head::None),
        _ => (LineKind::Dashed, Head::None, Head::Arrow),
    };
    Edge {
        from,
        to,
        label: Label::on_edge(&format!("<<{}>>", relation.relation_type.name()), Markup::None),
        start_label: None,
        end_label: None,
        times: 1,
        kind,
        start,
        end,
        sides: None,
        style: Style::default(),
    }
}

fn direction(direction: parse::Direction) -> Direction {
    match direction {
        parse::Direction::TB => Direction::Down,
        parse::Direction::BT => Direction::Up,
        parse::Direction::LR => Direction::Right,
        parse::Direction::RL => Direction::Left,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Rgb;
    use crate::requirement::read_source;

    fn read(body: &str) -> Diagram {
        read_source(&format!("requirementDiagram\n{body}\n")).unwrap()
    }

    #[test]
    fn a_requirement_is_its_type_and_name_over_its_fields() {
        let diagram = read("physicalRequirement a {\n id: 1\n text: be fast\n risk: low\n verifyMethod: analysis\n}");

        assert_eq!(diagram.nodes[0].label.lines, ["<<Physical Requirement>>", "a"]);
        assert_eq!(diagram.nodes[0].compartments[0].lines, ["ID: 1", "Text: be fast", "Risk: Low", "Verification: Analysis"]);
    }

    #[test]
    fn an_element_is_its_name_over_its_type_and_its_document() {
        let diagram = read("element e {\n type: word doc\n docRef: a/b\n}");

        assert_eq!(diagram.nodes[0].label.lines, ["<<Element>>", "e"]);
        assert_eq!(diagram.nodes[0].compartments[0].lines, ["Type: word doc", "Doc Ref: a/b"]);
    }

    #[test]
    fn a_block_without_fields_has_no_rule() {
        assert_eq!(read("requirement a {\n}").nodes[0].compartments.len(), 0);
    }

    #[test]
    fn a_containment_is_solid_from_a_crossed_ring_and_any_other_relation_a_dashed_arrow() {
        let diagram = read("element a {\n}\nelement b {\n}\na - contains -> b\na <- traces - b");

        let drawn: Vec<(End, LineKind, Head, Head)> =
            diagram.edges.iter().map(|edge| (edge.from, edge.kind, edge.start, edge.end)).collect();
        assert_eq!(
            drawn,
            [
                (End::Node(0), LineKind::Light, Head::Tips(&[Tip::CrossedRing]), Head::None),
                (End::Node(1), LineKind::Dashed, Head::None, Head::Arrow),
            ]
        );
        assert_eq!(diagram.edges[1].label.as_ref().map(|label| label.lines.clone()), Some(vec!["<<traces>>".to_owned()]));
    }

    #[test]
    fn a_relation_to_a_name_nothing_has_is_left_out() {
        assert_eq!(read("element a {\n}\na - traces -> b").edges.len(), 0);
    }

    #[test]
    fn an_element_replaces_the_requirement_it_shares_its_name_with() {
        let diagram = read("requirement a {\n id: 1\n}\nelement a {\n type: x\n}");

        assert_eq!(diagram.nodes.iter().map(|node| node.label.lines[0].as_str()).collect::<Vec<_>>(), ["<<Element>>"]);
    }

    #[test]
    fn a_class_and_a_style_colour_a_block_unless_styles_are_ignored() {
        let source = "requirementDiagram\nelement a:::x {\n}\nclassDef x fill:#f00\nstyle a color:#00f\n";
        let style = |styles| super::read(&crate::source::prepare(source), styles).unwrap().nodes[0].style;

        let drawn = Style { fill: Some(Rgb::new(255, 0, 0)), colour: Some(Rgb::new(0, 0, 255)), ..Style::default() };
        assert_eq!((style(Styles::Drawn), style(Styles::Ignored)), (drawn, Style::default()));
    }

    #[test]
    fn the_front_matter_s_title_is_kept_as_written() {
        let title = read_source("---\ntitle: Ship *it*\n---\nrequirementDiagram\n").unwrap().title;

        assert_eq!(title.map(|title| title.lines), Some(vec!["Ship *it*".to_owned()]));
    }
}
