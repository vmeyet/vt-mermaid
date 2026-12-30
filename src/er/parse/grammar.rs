//! Mermaid's ER grammar (`erDiagram.jison`), read top-down: accepting what its LALR parser accepts, and calling the db
//! in the order its actions do.

use super::Invalid;
use super::db::{Attribute, Db, Ends, Held};
use super::lexer::{Kind, Token};
use crate::error::Error;
use crate::source::cursor::Cursor;
use crate::source::is_space;

/// Reads `tokens` from `text` into `db`.
pub(super) fn parse(text: &str, tokens: &[Token], db: Db) -> Result<Db, Error> {
    let mut parser = Parser { cursor: Cursor::new(text, tokens), db, depth: 0 };
    parser.diagram()?;
    Ok(parser.db)
}

#[derive(Debug)]
struct Parser<'a> {
    cursor: Cursor<'a, Kind>,
    db: Db,
    /// Subgraphs open around the statement being read.
    depth: usize,
}

impl<'a> Parser<'a> {
    fn unexpected(&self) -> Invalid {
        self.cursor.unexpected().into()
    }

    /// `ER_DIAGRAM document EOF`.
    fn diagram(&mut self) -> Result<(), Error> {
        self.cursor.expect(Kind::ErDiagram)?;
        self.document()?;
        self.cursor.expect(Kind::Eof)?;
        self.cursor.expect(Kind::End)?;
        Ok(())
    }

    /// Statements one after the other, up to the end of the text, or to `end` inside a subgraph; what each hands a
    /// subgraph, in order.
    fn document(&mut self) -> Result<Vec<Held>, Error> {
        let mut held = Vec::new();
        loop {
            match self.cursor.peek() {
                Kind::Newline => {
                    self.cursor.advance();
                }
                Kind::Eof if self.depth == 0 => return Ok(held),
                Kind::SubgraphEnd if self.depth > 0 => return Ok(held),
                _ => held.extend(self.statement()?),
            }
        }
    }

    fn statement(&mut self) -> Result<Vec<Held>, Error> {
        let name = |text: &str| vec![Held::Name(text.to_owned())];
        match self.cursor.peek() {
            Kind::Direction(direction) => {
                self.cursor.advance();
                if self.depth == 0 {
                    self.db.set_direction(direction);
                    return Ok(Vec::new());
                }
                Ok(vec![Held::Direction(direction)])
            }
            Kind::AccTitle => {
                self.cursor.advance();
                Ok(name(self.cursor.expect(Kind::AccTitleValue)?.trim_matches(is_space)))
            }
            Kind::AccDescr => {
                self.cursor.advance();
                Ok(name(self.cursor.expect(Kind::AccDescrValue)?.trim_matches(is_space)))
            }
            Kind::AccDescrMultilineValue => Ok(name(self.cursor.advance().trim_matches(is_space))),
            Kind::ClassDef => {
                let keyword = self.cursor.advance();
                let (classes, css) = (self.id_list()?, self.css()?);
                self.separator()?;
                self.db.define(&classes, &css)?;
                Ok(name(keyword))
            }
            Kind::Style => {
                let keyword = self.cursor.advance();
                let (names, css) = (self.id_list()?, self.css()?);
                self.separator()?;
                self.db.add_styles(&names, &css)?;
                Ok(name(keyword))
            }
            Kind::Class => {
                let keyword = self.cursor.advance();
                let (names, classes) = (self.id_list()?, self.id_list()?);
                self.db.give(&names, &classes)?;
                Ok(name(keyword))
            }
            Kind::Subgraph => self.subgraph().map(|id| name(&id)),
            _ => self.entity_statement(),
        }
    }

    /// `subgraphHeader document END`.
    fn subgraph(&mut self) -> Result<String, Error> {
        self.cursor.advance();
        let id = self.entity_name()?;
        let title = if self.cursor.optional(Kind::Sqs).is_some() {
            let mut title = self.entity_name()?;
            while starts_entity_name(self.cursor.peek()) {
                title.push(' ');
                title.push_str(&self.entity_name()?);
            }
            self.cursor.expect(Kind::Sqe)?;
            title
        } else {
            id.clone()
        };
        self.separator()?;
        self.depth += 1;
        let held = self.document()?;
        self.cursor.expect(Kind::SubgraphEnd)?;
        self.depth -= 1;
        self.db.add_subgraph(&id, &held, &title)
    }

    /// A statement opening with an entity's name: an entity alone, with an alias, a style class or attributes, or a
    /// relationship to another.
    fn entity_statement(&mut self) -> Result<Vec<Held>, Error> {
        let name = self.entity_name()?;
        if self.cursor.optional(Kind::Sqs).is_some() {
            let alias = self.entity_name()?;
            self.cursor.expect(Kind::Sqe)?;
            let classes = self.classes()?;
            let attributes = self.block()?;
            self.db.add_entity(&name, &alias)?;
            if let Some(attributes) = attributes {
                self.db.add_attributes(&name, attributes)?;
            }
            self.db.give(&[&name], &classes)?;
            return Ok(vec![Held::Name(name)]);
        }
        let classes = self.classes()?;
        if matches!(self.cursor.peek(), Kind::Cardinality(_)) {
            return self.relationship(name, &classes);
        }
        let attributes = self.block()?;
        self.db.add_entity(&name, "")?;
        if let Some(attributes) = attributes {
            self.db.add_attributes(&name, attributes)?;
        }
        self.db.give(&[&name], &classes)?;
        Ok(vec![Held::Name(name)])
    }

    /// `relSpec entityName (STYLE_SEPARATOR idList)? COLON role`, after `from` and the classes given to it.
    fn relationship(&mut self, from: String, from_classes: &[&str]) -> Result<Vec<Held>, Error> {
        let before = self.cardinality()?;
        let identifying = match self.cursor.peek() {
            Kind::Identifying => true,
            Kind::NonIdentifying => false,
            _ => return Err(self.unexpected().into()),
        };
        self.cursor.advance();
        let after = self.cardinality()?;
        let to = self.entity_name()?;
        let to_classes = self.classes()?;
        self.cursor.expect(Kind::Colon)?;
        let role = match self.cursor.peek() {
            Kind::Word | Kind::EntityName => self.cursor.advance().replace('"', ""),
            Kind::UnicodeText => self.cursor.advance().to_owned(),
            _ => return Err(self.unexpected().into()),
        };
        self.db.add_entity(&from, "")?;
        self.db.add_entity(&to, "")?;
        self.db.add_relationship(&from, &role, &to, Ends { before, after, identifying })?;
        self.db.give(&[&from], from_classes)?;
        self.db.give(&[&to], &to_classes)?;
        Ok(vec![Held::Name(from), Held::Name(to)])
    }

    fn cardinality(&mut self) -> Result<super::lexer::Cardinality, Invalid> {
        match self.cursor.peek() {
            Kind::Cardinality(cardinality) => {
                self.cursor.advance();
                Ok(cardinality)
            }
            _ => Err(self.unexpected()),
        }
    }

    /// `STYLE_SEPARATOR idList`, none when not there.
    fn classes(&mut self) -> Result<Vec<&'a str>, Invalid> {
        if self.cursor.optional(Kind::StyleSeparator).is_some() { self.id_list() } else { Ok(Vec::new()) }
    }

    /// `BLOCK_START attributes? BLOCK_STOP`, when there.
    fn block(&mut self) -> Result<Option<Vec<Attribute>>, Invalid> {
        if self.cursor.optional(Kind::BlockStart).is_none() {
            return Ok(None);
        }
        let mut attributes = Vec::new();
        while self.cursor.optional(Kind::BlockStop).is_none() {
            attributes.push(self.attribute()?);
        }
        Ok(Some(attributes))
    }

    /// `attributeType attributeName attributeKeyTypeList? attributeComment?`.
    fn attribute(&mut self) -> Result<Attribute, Invalid> {
        let mut kind = self.cursor.expect(Kind::AttributeWord)?.to_owned();
        if self.cursor.optional(Kind::Char('?')).is_some() {
            kind.push('?');
        }
        let name = self.cursor.expect(Kind::AttributeWord)?.to_owned();
        let mut keys = Vec::new();
        if let Some(key) = self.cursor.optional(Kind::AttributeKey) {
            keys.push(key.to_owned());
            while self.cursor.optional(Kind::Char(',')).is_some() {
                keys.push(self.cursor.expect(Kind::AttributeKey)?.to_owned());
            }
        }
        let comment = self.cursor.optional(Kind::Comment).map(|comment| comment.replace('"', "")).unwrap_or_default();
        Ok(Attribute { kind, name, keys, comment })
    }

    /// `entityName`: a name in quotes, a word or a number.
    fn entity_name(&mut self) -> Result<String, Invalid> {
        match self.cursor.peek() {
            Kind::EntityName => Ok(self.cursor.advance().replace('"', "")),
            kind if starts_entity_name(kind) => Ok(self.cursor.advance().to_owned()),
            _ => Err(self.unexpected()),
        }
    }

    /// `idList`: names apart by commas.
    fn id_list(&mut self) -> Result<Vec<&'a str>, Invalid> {
        let mut ids = Vec::new();
        loop {
            if !matches!(self.cursor.peek(), Kind::UnicodeText | Kind::StyleText) {
                return Err(self.unexpected());
            }
            ids.push(self.cursor.advance());
            if self.cursor.optional(Kind::Comma).is_none() {
                return Ok(ids);
            }
        }
    }

    /// `stylesOpt`: styles apart by commas, each one or more pieces.
    fn css(&mut self) -> Result<String, Invalid> {
        let is_piece = |kind| matches!(kind, Kind::StyleText | Kind::Num | Kind::Colon | Kind::Brkt);
        Ok(self.cursor.joined(is_piece, Kind::Comma)?)
    }

    /// `SEMI`, `NEWLINE` or `EOF`.
    fn separator(&mut self) -> Result<(), Invalid> {
        if matches!(self.cursor.peek(), Kind::Semi | Kind::Newline | Kind::Eof) {
            self.cursor.advance();
            Ok(())
        } else {
            Err(self.unexpected())
        }
    }
}

fn starts_entity_name(kind: Kind) -> bool {
    matches!(kind, Kind::EntityName | Kind::UnicodeText | Kind::Num | Kind::DecimalNum | Kind::EntityOne)
}

#[cfg(test)]
mod tests {
    use super::super::{Limits, parse as read};

    #[test]
    fn a_relationship_reads_both_cardinalities_its_line_and_its_role() {
        let diagram = read("erDiagram\n  CUSTOMER |o..|{ ORDER : \"places many\"\n", Limits::DRAWN).unwrap();

        let relationship = &diagram.relationships[0];
        assert_eq!((relationship.from.as_str(), relationship.to.as_str()), ("entity-CUSTOMER-0", "entity-ORDER-1"));
        assert_eq!((relationship.role.as_str(), relationship.identifying), ("places many", false));
    }

    #[test]
    fn statements_may_share_a_line() {
        let diagram = read("erDiagram\n  A B\n", Limits::DRAWN).unwrap();

        assert_eq!(diagram.entities.len(), 2);
    }

    #[test]
    fn an_entity_reads_its_alias_and_attributes() {
        let diagram = read("erDiagram\n  p[Person] {\n    string name PK \"full\"\n  }\n", Limits::DRAWN).unwrap();

        let entity = &diagram.entities[0];
        assert_eq!((entity.name.as_str(), entity.alias.as_str()), ("p", "Person"));
        assert_eq!((entity.attributes[0].keys.as_slice(), entity.attributes[0].comment.as_str()), (["PK".to_owned()].as_slice(), "full"));
    }
}
