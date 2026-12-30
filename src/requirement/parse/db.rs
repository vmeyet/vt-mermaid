//! Mermaid's requirement db (`requirementDb.ts`): what each statement adds to the diagram, in the order written.

use std::collections::HashMap;

use super::Limits;
use super::lexer::{RelationType, RequirementType, RiskLevel, VerifyType};
use crate::error::Error;
use crate::source::direction::Direction;
use crate::style::{self, Classes, Declarations, Style};

/// A statement, as the grammar's actions hand it to the db.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum Statement {
    Direction(Direction),
    Requirement {
        requirement: Requirement,
        classes: Vec<String>,
    },
    Element {
        element: Element,
        classes: Vec<String>,
    },
    Relation(Relation),
    /// `style`: the declarations of each block named.
    Style {
        names: Vec<String>,
        css: String,
    },
    ClassDef {
        classes: Vec<String>,
        css: String,
    },
    /// `class` and `:::`: the classes given to each block named.
    Class {
        names: Vec<String>,
        classes: Vec<String>,
    },
}

/// A requirement diagram as mermaid's db holds it once the source is read.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(in crate::requirement) struct RequirementDiagram {
    pub(in crate::requirement) direction: Direction,
    /// In the order written, as are the elements and the relations.
    pub(in crate::requirement) requirements: Vec<Requirement>,
    pub(in crate::requirement) elements: Vec<Element>,
    pub(in crate::requirement) relations: Vec<Relation>,
    classes: Classes,
}

impl RequirementDiagram {
    /// The style of a block given `styling`: each class it is given in turn, then its own `style`.
    pub(in crate::requirement) fn style(&self, styling: &Styling) -> Style {
        self.classes.style(&styling.classes, styling.own)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(in crate::requirement) struct Requirement {
    pub(in crate::requirement) name: String,
    pub(in crate::requirement) requirement_type: RequirementType,
    pub(in crate::requirement) id: Option<String>,
    pub(in crate::requirement) text: Option<String>,
    pub(in crate::requirement) risk: Option<RiskLevel>,
    pub(in crate::requirement) verify_method: Option<VerifyType>,
    pub(in crate::requirement) styling: Styling,
}

impl Requirement {
    /// A requirement without any field.
    pub(super) fn new(name: String, requirement_type: RequirementType) -> Self {
        Self { name, requirement_type, id: None, text: None, risk: None, verify_method: None, styling: Styling::default() }
    }
}

/// What satisfies or verifies a requirement: a document, a test suite, a part of the system.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(in crate::requirement) struct Element {
    pub(in crate::requirement) name: String,
    pub(in crate::requirement) element_type: Option<String>,
    pub(in crate::requirement) doc_ref: Option<String>,
    pub(in crate::requirement) styling: Styling,
}

impl Element {
    /// An element without any field.
    pub(super) fn new(name: String) -> Self {
        Self { name, element_type: None, doc_ref: None, styling: Styling::default() }
    }
}

/// The styles given to one requirement or element.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(in crate::requirement) struct Styling {
    /// By `class` and `:::`, in turn.
    classes: Vec<String>,
    /// Its `style` statements, the later over the earlier.
    own: Declarations,
}

/// A relation between two blocks, by their names: mermaid's db never checks they are there.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(in crate::requirement) struct Relation {
    pub(in crate::requirement) relation_type: RelationType,
    pub(in crate::requirement) from: String,
    pub(in crate::requirement) to: String,
}

/// The diagram `statements` make; refused once it holds more than `limits` allow.
pub(super) fn apply(statements: Vec<Statement>, limits: Limits) -> Result<RequirementDiagram, Error> {
    let mut db = Db::new(limits);
    statements.into_iter().try_for_each(|statement| db.add(statement))?;
    Ok(db.diagram)
}

#[derive(Debug)]
struct Db {
    diagram: RequirementDiagram,
    requirement_index: HashMap<String, usize>,
    element_index: HashMap<String, usize>,
    limits: Limits,
}

impl Db {
    fn new(limits: Limits) -> Self {
        let diagram = RequirementDiagram {
            direction: Direction::TB,
            requirements: Vec::new(),
            elements: Vec::new(),
            relations: Vec::new(),
            classes: Classes::default(),
        };
        Self { diagram, requirement_index: HashMap::new(), element_index: HashMap::new(), limits }
    }

    fn add(&mut self, statement: Statement) -> Result<(), Error> {
        match statement {
            Statement::Direction(direction) => {
                self.diagram.direction = direction;
                Ok(())
            }
            Statement::Requirement { requirement, classes } => {
                let name = requirement.name.clone();
                self.add_requirement(requirement)?;
                self.give(&[name], &classes)
            }
            Statement::Element { element, classes } => {
                let name = element.name.clone();
                self.add_element(element)?;
                self.give(&[name], &classes)
            }
            Statement::Relation(relation) => self.add_relation(relation),
            Statement::Style { names, css } => self.add_styles(&names, &css),
            Statement::ClassDef { classes, css } => self.define(&classes, &css),
            Statement::Class { names, classes } => self.give(&names, &classes),
        }
    }

    /// `addRequirement`: the first requirement of a name counts.
    fn add_requirement(&mut self, requirement: Requirement) -> Result<(), Error> {
        if self.requirement_index.contains_key(&requirement.name) {
            return Ok(());
        }
        self.requirement_index.insert(requirement.name.clone(), self.diagram.requirements.len());
        self.diagram.requirements.push(requirement);
        self.check_nodes()
    }

    /// `addElement`: the first element of a name counts, whether or not a requirement has it.
    fn add_element(&mut self, element: Element) -> Result<(), Error> {
        if self.element_index.contains_key(&element.name) {
            return Ok(());
        }
        self.element_index.insert(element.name.clone(), self.diagram.elements.len());
        self.diagram.elements.push(element);
        self.check_nodes()
    }

    fn check_nodes(&self) -> Result<(), Error> {
        let nodes = self.diagram.requirements.len() + self.diagram.elements.len();
        if nodes > self.limits.nodes { Err(Error::TooManyNodes { nodes }) } else { Ok(()) }
    }

    fn add_relation(&mut self, relation: Relation) -> Result<(), Error> {
        self.diagram.relations.push(relation);
        let edges = self.diagram.relations.len();
        if edges > self.limits.edges { Err(Error::TooManyEdges { edges }) } else { Ok(()) }
    }

    /// `setCssStyle`: the names after the first that names nothing yet are left out.
    fn add_styles(&mut self, names: &[String], css: &str) -> Result<(), Error> {
        style::check_styled_ids(names.len())?;
        let declarations = Declarations::read(css)?;
        for name in names {
            let Some(styling) = self.styling(name) else { break };
            styling.own = styling.own.then(declarations);
        }
        Ok(())
    }

    /// `defineClass`.
    fn define(&mut self, classes: &[String], css: &str) -> Result<(), Error> {
        style::check_styled_ids(classes.len())?;
        let declarations = Declarations::read(css)?;
        classes.iter().try_for_each(|class| self.diagram.classes.define(class, declarations))
    }

    /// `setClass`: a name that names nothing yet is left out.
    fn give(&mut self, names: &[String], classes: &[String]) -> Result<(), Error> {
        style::check_styled_ids(names.len())?;
        for name in names {
            let Some(styling) = self.styling(name) else { continue };
            style::check_node_classes(styling.classes.len() + classes.len())?;
            styling.classes.extend_from_slice(classes);
        }
        Ok(())
    }

    /// The styles of the requirement `name`, else of the element.
    fn styling(&mut self, name: &str) -> Option<&mut Styling> {
        if let Some(&index) = self.requirement_index.get(name) {
            return Some(&mut self.diagram.requirements[index].styling);
        }
        let &index = self.element_index.get(name)?;
        Some(&mut self.diagram.elements[index].styling)
    }
}

#[cfg(test)]
mod tests {
    use super::super::parse;
    use super::*;
    use crate::error::{MAX_NODE_CLASSES, MAX_STYLED_IDS};

    fn read(body: &str) -> Result<RequirementDiagram, Error> {
        parse(&format!("requirementDiagram\n{body}\n"), Limits::DRAWN)
    }

    /// The style the first requirement of `body` draws.
    fn first_style(body: &str) -> Style {
        let diagram = read(body).unwrap();
        diagram.style(&diagram.requirements[0].styling)
    }

    fn style(css: &str) -> Style {
        Declarations::read(css).unwrap().style()
    }

    #[test]
    fn the_first_requirement_and_the_first_element_of_a_name_count() {
        let diagram = read("requirement a {\n id: 1\n}\nrequirement a {\n id: 2\n}\nelement a {\n type: x\n}\nelement a {\n}").unwrap();

        assert_eq!(diagram.requirements.iter().map(|requirement| requirement.id.as_deref()).collect::<Vec<_>>(), [Some("1")]);
        assert_eq!(diagram.elements.iter().map(|element| element.element_type.as_deref()).collect::<Vec<_>>(), [Some("x")]);
    }

    #[test]
    fn a_relation_to_a_name_nothing_has_is_kept() {
        assert_eq!(read("a - traces -> b").unwrap().relations.len(), 1);
    }

    #[test]
    fn a_block_draws_its_classes_in_turn_under_its_own_style() {
        let body =
            "requirement a:::x {\n}\nclass a y\nstyle a color:#00f\nclassDef x fill:#f00,stroke:#f00,color:#f00\nclassDef y stroke:#0f0";

        assert_eq!(first_style(body), style("fill:#f00,stroke:#0f0,color:#00f"));
    }

    #[test]
    fn a_class_or_a_style_given_before_its_block_is_left_out() {
        assert_eq!(first_style("classDef x fill:#f00\nclass a x\nstyle a color:#00f\nrequirement a {\n}"), Style::default());
    }

    #[test]
    fn a_style_stops_at_the_first_name_nothing_has() {
        assert_eq!(first_style("requirement a {\n}\nstyle b,a fill:#f00"), Style::default());
        assert_eq!(first_style("requirement a {\n}\nclassDef x fill:#f00\nclass b,a x"), style("fill:#f00"));
    }

    #[test]
    fn a_name_a_requirement_and_an_element_share_styles_the_requirement() {
        let diagram = read("requirement a {\n}\nelement a {\n}\nstyle a fill:#f00").unwrap();

        assert_eq!(diagram.style(&diagram.requirements[0].styling), style("fill:#f00"));
        assert_eq!(diagram.style(&diagram.elements[0].styling), Style::default());
    }

    #[test]
    fn a_block_given_classes_up_to_the_limit_is_read_and_one_over_refused() {
        let given = |count: usize| read(&format!("requirement a {{\n}}\nclass a {}", vec!["x"; count].join(","))).map(|_| ());

        assert_eq!(given(MAX_NODE_CLASSES), Ok(()));
        assert_eq!(given(MAX_NODE_CLASSES + 1), Err(Error::TooManyNodeClasses { classes: MAX_NODE_CLASSES + 1 }));
    }

    #[test]
    fn a_styling_statement_names_as_many_blocks_as_the_limit_and_one_over_is_refused() {
        for (statement, end) in [("style", "fill:red"), ("classDef", "fill:red"), ("class", "x")] {
            let named = |count: usize| read(&format!("{statement} {} {end}", vec!["a"; count].join(","))).map(|_| ());

            assert_eq!(named(MAX_STYLED_IDS), Ok(()), "{statement}");
            assert_eq!(named(MAX_STYLED_IDS + 1), Err(Error::TooManyStyledIds { ids: MAX_STYLED_IDS + 1 }), "{statement}");
        }
    }
}
