//! What the grammar's actions hand mermaid's requirement db (`requirementDb.ts`), in the order written.

use super::lexer::{Direction, RelationType, RequirementType, RiskLevel, VerifyType};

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

#[derive(Debug, Clone, PartialEq, Eq)]
pub(in crate::requirement) struct Requirement {
    pub(in crate::requirement) name: String,
    pub(in crate::requirement) requirement_type: RequirementType,
    pub(in crate::requirement) id: Option<String>,
    pub(in crate::requirement) text: Option<String>,
    pub(in crate::requirement) risk: Option<RiskLevel>,
    pub(in crate::requirement) verify_method: Option<VerifyType>,
}

impl Requirement {
    /// A requirement without any field.
    pub(super) fn new(name: String, requirement_type: RequirementType) -> Self {
        Self { name, requirement_type, id: None, text: None, risk: None, verify_method: None }
    }
}

/// What satisfies or verifies a requirement: a document, a test suite, a part of the system.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(in crate::requirement) struct Element {
    pub(in crate::requirement) name: String,
    pub(in crate::requirement) element_type: Option<String>,
    pub(in crate::requirement) doc_ref: Option<String>,
}

impl Element {
    /// An element without any field.
    pub(super) fn new(name: String) -> Self {
        Self { name, element_type: None, doc_ref: None }
    }
}

/// A relation between two blocks, by their names: mermaid's db never checks they are there.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(in crate::requirement) struct Relation {
    pub(in crate::requirement) relation_type: RelationType,
    pub(in crate::requirement) from: String,
    pub(in crate::requirement) to: String,
}
