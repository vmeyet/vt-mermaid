//! Mermaid's requirement grammar (`requirementDiagram.jison`), read top-down: accepting what its LALR parser accepts,
//! each statement in the order written.
//!
//! A line end is needed only after the header, a `{` and each field, so other statements may share a line.

use super::Invalid;
use super::db::{Element, Relation, Requirement, Statement};
use super::lexer::{Kind, RelationType, RequirementType, RiskLevel, Token, VerifyType};
use crate::source::cursor::Cursor;
use crate::source::is_space;

/// The statements of `tokens`, read from `text`; accessibility statements are read and left out.
pub(super) fn parse(text: &str, tokens: &[Token]) -> Result<Vec<Statement>, Invalid> {
    let mut parser = Parser { cursor: Cursor::new(text, tokens) };
    parser.diagram()
}

#[derive(Debug)]
struct Parser<'a> {
    cursor: Cursor<'a, Kind>,
}

impl Parser<'_> {
    fn unexpected(&self) -> Invalid {
        self.cursor.unexpected().into()
    }

    /// `RD NEWLINE diagram EOF`; mermaid never reads an accessibility statement before the header, as it finds no
    /// diagram there.
    fn diagram(&mut self) -> Result<Vec<Statement>, Invalid> {
        self.cursor.expect(Kind::RequirementDiagram)?;
        self.cursor.expect(Kind::Newline)?;
        let mut statements = Vec::new();
        while self.cursor.optional(Kind::Eof).is_none() {
            statements.extend(self.statement()?);
        }
        self.cursor.expect(Kind::End)?;
        Ok(statements)
    }

    fn statement(&mut self) -> Result<Option<Statement>, Invalid> {
        let statement = match self.cursor.peek() {
            Kind::RequirementType(requirement_type) => self.requirement(requirement_type)?,
            Kind::Element => self.element()?,
            Kind::Unquoted | Kind::Quoted => self.relation_or_classes()?,
            Kind::Direction(direction) => {
                self.cursor.advance();
                Statement::Direction(direction)
            }
            Kind::Style => {
                self.cursor.advance();
                Statement::Style { names: self.names()?, css: self.css()? }
            }
            Kind::ClassDef => {
                self.cursor.advance();
                Statement::ClassDef { classes: self.names()?, css: self.css()? }
            }
            Kind::Class => {
                self.cursor.advance();
                Statement::Class { names: self.names()?, classes: self.names()? }
            }
            _ => {
                self.accessibility_or_line_end()?;
                return Ok(None);
            }
        };
        Ok(Some(statement))
    }

    fn accessibility_or_line_end(&mut self) -> Result<(), Invalid> {
        match self.cursor.peek() {
            Kind::AccTitle => {
                self.cursor.advance();
                self.cursor.expect(Kind::AccTitleValue)?;
            }
            Kind::AccDescr => {
                self.cursor.advance();
                self.cursor.expect(Kind::AccDescrValue)?;
            }
            Kind::AccDescrMultilineValue | Kind::Newline => {
                self.cursor.advance();
            }
            _ => return Err(self.unexpected()),
        }
        Ok(())
    }

    /// `requirementType requirementName (STYLE_SEPARATOR idList)? STRUCT_START NEWLINE requirementBody`.
    fn requirement(&mut self, requirement_type: RequirementType) -> Result<Statement, Invalid> {
        self.cursor.advance();
        let mut requirement = Requirement::new(self.name()?, requirement_type);
        let classes = self.classes_then_body()?;
        while self.cursor.optional(Kind::StructStop).is_none() {
            requirement = self.requirement_field(requirement)?;
        }
        Ok(Statement::Requirement { requirement, classes })
    }

    /// A field and its line end, or a line end alone. The parser builds a body from its last field to its first, so of
    /// a field written twice the first counts.
    fn requirement_field(&mut self, requirement: Requirement) -> Result<Requirement, Invalid> {
        let requirement = match self.cursor.peek() {
            Kind::Newline => requirement,
            Kind::Id => Requirement { id: requirement.id.or(Some(self.text_field()?)), ..requirement },
            Kind::Text => Requirement { text: requirement.text.or(Some(self.text_field()?)), ..requirement },
            Kind::Risk => Requirement { risk: requirement.risk.or(Some(self.risk_level()?)), ..requirement },
            Kind::VerifyMethod => Requirement { verify_method: requirement.verify_method.or(Some(self.verify_type()?)), ..requirement },
            _ => return Err(self.unexpected()),
        };
        self.cursor.expect(Kind::Newline)?;
        Ok(requirement)
    }

    /// `ELEMENT elementName (STYLE_SEPARATOR idList)? STRUCT_START NEWLINE elementBody`.
    fn element(&mut self) -> Result<Statement, Invalid> {
        self.cursor.advance();
        let mut element = Element::new(self.name()?);
        let classes = self.classes_then_body()?;
        while self.cursor.optional(Kind::StructStop).is_none() {
            element = self.element_field(element)?;
        }
        Ok(Statement::Element { element, classes })
    }

    /// As [`Parser::requirement_field`].
    fn element_field(&mut self, element: Element) -> Result<Element, Invalid> {
        let element = match self.cursor.peek() {
            Kind::Newline => element,
            Kind::Type => Element { element_type: element.element_type.or(Some(self.text_field()?)), ..element },
            Kind::DocRef => Element { doc_ref: element.doc_ref.or(Some(self.text_field()?)), ..element },
            _ => return Err(self.unexpected()),
        };
        self.cursor.expect(Kind::Newline)?;
        Ok(element)
    }

    /// The classes after `:::`, if any, then the `{` opening a body and its line end.
    fn classes_then_body(&mut self) -> Result<Vec<String>, Invalid> {
        let classes = if self.cursor.optional(Kind::StyleSeparator).is_some() { self.names()? } else { Vec::new() };
        self.cursor.expect(Kind::StructStart)?;
        self.cursor.expect(Kind::Newline)?;
        Ok(classes)
    }

    fn text_field(&mut self) -> Result<String, Invalid> {
        self.field_name()?;
        self.name()
    }

    fn risk_level(&mut self) -> Result<RiskLevel, Invalid> {
        self.field_name()?;
        let Kind::RiskLevel(risk) = self.cursor.peek() else { return Err(self.unexpected()) };
        self.cursor.advance();
        Ok(risk)
    }

    fn verify_type(&mut self) -> Result<VerifyType, Invalid> {
        self.field_name()?;
        let Kind::VerifyType(verify_type) = self.cursor.peek() else { return Err(self.unexpected()) };
        self.cursor.advance();
        Ok(verify_type)
    }

    fn field_name(&mut self) -> Result<(), Invalid> {
        self.cursor.advance();
        self.cursor.expect(Kind::Colon)?;
        Ok(())
    }

    /// `id - relationship -> id`, `id <- relationship - id`, whose ends are the other way round, or `id:::idList`.
    fn relation_or_classes(&mut self) -> Result<Statement, Invalid> {
        let first = self.name()?;
        match self.cursor.peek() {
            Kind::Line => {
                let relation_type = self.relation_type()?;
                self.cursor.expect(Kind::ArrowRight)?;
                Ok(Statement::Relation(Relation { relation_type, from: first, to: self.name()? }))
            }
            Kind::ArrowLeft => {
                let relation_type = self.relation_type()?;
                self.cursor.expect(Kind::Line)?;
                Ok(Statement::Relation(Relation { relation_type, from: self.name()?, to: first }))
            }
            Kind::StyleSeparator => {
                self.cursor.advance();
                Ok(Statement::Class { names: vec![first], classes: self.names()? })
            }
            _ => Err(self.unexpected()),
        }
    }

    /// The type of a relation, after the mark that starts its line.
    fn relation_type(&mut self) -> Result<RelationType, Invalid> {
        self.cursor.advance();
        let Kind::RelationType(relation_type) = self.cursor.peek() else { return Err(self.unexpected()) };
        self.cursor.advance();
        Ok(relation_type)
    }

    /// `unqString | qString`: spaces around text without quotes are left out, those inside quotes kept.
    fn name(&mut self) -> Result<String, Invalid> {
        match self.cursor.peek() {
            Kind::Unquoted => Ok(self.cursor.advance().trim_matches(is_space).to_owned()),
            Kind::Quoted => Ok(self.cursor.advance().to_owned()),
            _ => Err(self.unexpected()),
        }
    }

    /// `idList`: names apart by commas.
    fn names(&mut self) -> Result<Vec<String>, Invalid> {
        let mut names = Vec::new();
        loop {
            names.push(if let Some(name) = self.cursor.optional(Kind::Alpha) { name.to_owned() } else { self.name()? });
            if self.cursor.optional(Kind::Comma).is_none() {
                return Ok(names);
            }
        }
    }

    /// `stylesOpt`: declarations apart by commas, the spaces inside each left out as the lexer skips them.
    fn css(&mut self) -> Result<String, Invalid> {
        let is_part = |kind| matches!(kind, Kind::Alpha | Kind::StyleMark);
        let mut css = String::new();
        loop {
            if !is_part(self.cursor.peek()) {
                return Err(self.unexpected());
            }
            while is_part(self.cursor.peek()) {
                css.push_str(self.cursor.advance());
            }
            if self.cursor.optional(Kind::Comma).is_none() {
                return Ok(css);
            }
            css.push(',');
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::lexer::tokens;
    use super::*;
    use crate::source::direction::Direction;

    fn read(body: &str) -> Result<Vec<Statement>, Invalid> {
        let text = format!("requirementDiagram\n{body}\n");
        parse(&text, &tokens(&text)?)
    }

    fn names(names: &[&str]) -> Vec<String> {
        names.iter().map(|&name| name.to_owned()).collect()
    }

    #[test]
    fn a_requirement_reads_its_fields_and_classes() {
        let body = "functionalRequirement a b:::x, y {\n  id: 1.2\n\n  text: \" some text \"\n  risk: High\n  verifyMethod: test\n}";

        let requirement = Requirement {
            id: Some("1.2".to_owned()),
            text: Some(" some text ".to_owned()),
            risk: Some(RiskLevel::High),
            verify_method: Some(VerifyType::Test),
            ..Requirement::new("a b".to_owned(), RequirementType::Functional)
        };
        assert_eq!(read(body), Ok(vec![Statement::Requirement { requirement, classes: names(&["x", "y"]) }]));
    }

    #[test]
    fn an_element_reads_its_fields_and_the_first_of_a_field_written_twice_counts() {
        let element =
            Element { element_type: Some("word doc".to_owned()), doc_ref: Some("a/b".to_owned()), ..Element::new("e".to_owned()) };

        assert_eq!(
            read("element e {\n type: word doc\n docRef: a/b\n type: other\n}"),
            Ok(vec![Statement::Element { element, classes: Vec::new() }])
        );
    }

    #[test]
    fn a_relation_written_leftwards_goes_from_its_last_name() {
        let relation =
            |relation_type, from: &str, to: &str| Statement::Relation(Relation { relation_type, from: from.to_owned(), to: to.to_owned() });

        assert_eq!(
            read("a - traces -> b\na <- copies - b"),
            Ok(vec![relation(RelationType::Traces, "a", "b"), relation(RelationType::Copies, "b", "a")])
        );
    }

    #[test]
    fn styling_statements_read_their_names_and_declarations_without_spaces() {
        let statements = read("classDef x,y fill: #f00, stroke-width:2px\nstyle a,\"b c\" color:red\nclass a,b x\na:::x,y").unwrap();

        assert_eq!(
            statements,
            [
                Statement::ClassDef { classes: names(&["x", "y"]), css: "fill:#f00,stroke-width:2px".to_owned() },
                Statement::Style { names: names(&["a", "b c"]), css: "color:red".to_owned() },
                Statement::Class { names: names(&["a", "b"]), classes: names(&["x"]) },
                Statement::Class { names: names(&["a"]), classes: names(&["x", "y"]) },
            ]
        );
    }

    #[test]
    fn a_direction_is_read_and_accessibility_statements_left_out() {
        assert_eq!(read("accTitle: a\naccDescr: b\naccDescr {\nc\n}\ndirection RL"), Ok(vec![Statement::Direction(Direction::RL)]));
    }

    #[test]
    fn a_blank_after_a_brace_hides_the_line_end_it_needs() {
        assert!(read("element e {\n}").is_ok());
        assert!(read("element e { \n}").is_err());
    }

    #[test]
    fn a_keyword_is_no_name() {
        assert!(read("element test {\n}").is_err());
        assert!(read("element e {\n type: high\n}").is_err());
    }

    #[test]
    fn a_title_statement_is_refused() {
        assert!(read("title My diagram").is_err());
    }

    #[test]
    fn a_body_left_open_is_refused_at_the_end_of_the_text() {
        assert_eq!(read("element e {").unwrap_err().to_string(), "unexpected end of text on line 3");
    }
}
