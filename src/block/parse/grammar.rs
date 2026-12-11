//! Mermaid's block grammar (`block.jison`), read top-down: accepting what its LALR parser accepts, and handing the db
//! the statements its actions build, flattened in the order `populateBlockDatabase` walks them.
//!
//! A link after a link (`a --> b --> c`) is refused, where mermaid keeps only the last link, from a block without an id.

use super::Invalid;
use super::db::{Arrow, Node, Shape, Statement};
use super::lexer::{Kind, Token};
use crate::source::is_space;
use crate::source::lexer::line_of;

/// The statements of `tokens`, read from `text`, flattened in the order mermaid applies them.
pub(super) fn parse(text: &str, tokens: &[Token]) -> Result<Vec<Statement>, Invalid> {
    let mut parser = Parser { text, tokens, at: 0, statements: Vec::new() };
    parser.diagram()?;
    Ok(parser.statements)
}

#[derive(Debug)]
struct Parser<'a> {
    text: &'a str,
    tokens: &'a [Token],
    at: usize,
    statements: Vec<Statement>,
}

impl<'a> Parser<'a> {
    fn peek(&self) -> Kind {
        self.tokens.get(self.at).map_or(Kind::Finished, |token| token.kind)
    }

    /// The token at hand; the last one is always `Finished`, so reading never runs past it.
    fn advance(&mut self) -> &'a str {
        let token = self.token();
        self.at = (self.at + 1).min(self.tokens.len().saturating_sub(1));
        &self.text[token.start..token.end]
    }

    fn token(&self) -> Token {
        self.tokens.get(self.at).copied().unwrap_or(Token { kind: Kind::Finished, start: self.text.len(), end: self.text.len() })
    }

    fn expect(&mut self, kind: Kind) -> Result<&'a str, Invalid> {
        if self.peek() == kind { Ok(self.advance()) } else { Err(self.unexpected()) }
    }

    fn unexpected(&self) -> Invalid {
        let token = self.token();
        let found = match token.kind {
            Kind::Eof | Kind::Finished => "end of text".to_owned(),
            _ => format!("{:?}", &self.text[token.start..token.end]),
        };
        Invalid::Unexpected { line: line_of(self.text, token.start), found }
    }

    /// `BLOCK_DIAGRAM_KEY document EOF`: the composites a document opens are a stack, so nesting never deepens the call
    /// stack.
    fn diagram(&mut self) -> Result<(), Invalid> {
        self.expect(Kind::BlockDiagramKey)?;
        // Whether each document open, the diagram's own first, holds a statement yet: none may be empty.
        let mut filled = vec![false];
        loop {
            match self.peek() {
                Kind::Eof if filled == [true] => break,
                Kind::End if filled.len() > 1 && filled.last() == Some(&true) => {
                    self.advance();
                    filled.pop();
                    self.statements.push(Statement::Close);
                }
                kind => {
                    self.statement()?;
                    if let Some(last) = filled.last_mut() {
                        *last = true;
                    }
                    if matches!(kind, Kind::BlockDiagramKey | Kind::IdBlock) {
                        filled.push(false);
                    }
                }
            }
        }
        self.expect(Kind::Eof)?;
        self.expect(Kind::Finished)?;
        Ok(())
    }

    fn statement(&mut self) -> Result<(), Invalid> {
        let statement = match self.peek() {
            Kind::BlockDiagramKey => {
                self.advance();
                Statement::Open(None)
            }
            Kind::IdBlock => {
                self.advance();
                Statement::Open(Some(self.sized_node()?))
            }
            Kind::Columns(columns) => {
                self.advance();
                Statement::Columns(columns)
            }
            Kind::SpaceBlock(columns) => {
                self.advance();
                Statement::Space(columns)
            }
            Kind::ClassDef => {
                self.advance();
                self.expect(Kind::ClassDefId)?;
                self.expect(Kind::StyleData)?;
                return Ok(());
            }
            Kind::Class => {
                self.advance();
                let ids = self.expect(Kind::EntityIds)?.to_owned();
                self.expect(Kind::StyleData)?;
                Statement::Class(ids)
            }
            Kind::Style => {
                self.advance();
                let ids = self.expect(Kind::EntityIds)?.to_owned();
                let styled = !self.expect(Kind::StyleData)?.trim_matches(is_space).is_empty();
                Statement::Style { ids, styled }
            }
            Kind::NodeId => self.node_statement()?,
            _ => return Err(self.unexpected()),
        };
        self.statements.push(statement);
        Ok(())
    }

    /// `node SIZE?`, or `node SIZE? link node`: the first block of a link loses its width.
    fn node_statement(&mut self) -> Result<Statement, Invalid> {
        let from = self.sized_node()?;
        if !matches!(self.peek(), Kind::Link | Kind::StartLink) {
            return Ok(Statement::Block(from));
        }
        let (label, line) = self.link()?;
        let to = self.node()?;
        Ok(Statement::Edge { from: Node { width: 1, ..from }, to, label, arrow: Arrow::of(line) })
    }

    fn sized_node(&mut self) -> Result<Node, Invalid> {
        let node = self.node()?;
        let Kind::Size(width) = self.peek() else { return Ok(node) };
        self.advance();
        Ok(Node { width, ..node })
    }

    /// `NODE_ID`, then a shape around a string, or a block arrow's string and directions.
    fn node(&mut self) -> Result<Node, Invalid> {
        let node = Node::named(self.expect(Kind::NodeId)?);
        match self.peek() {
            Kind::NodeDStart => {
                let opening = self.advance();
                let label = self.expect(Kind::Str)?.to_owned();
                let closing = self.expect(Kind::NodeDEnd)?;
                Ok(Node { label: Some(label), shape: Shape::of(opening, closing), ..node })
            }
            Kind::BlockArrowStart => {
                self.advance();
                let label = self.expect(Kind::Str)?.to_owned();
                let mut directions = Vec::new();
                while let Kind::Dir(direction) = self.peek() {
                    self.advance();
                    directions.push(direction);
                }
                if directions.is_empty() {
                    return Err(self.unexpected());
                }
                self.expect(Kind::BlockArrowEnd)?;
                Ok(Node { label: Some(label), shape: Shape::BlockArrow, directions, ..node })
            }
            _ => Ok(node),
        }
    }

    /// `LINK`, or `START_LINK LINK_LABEL STR LINK`: the label, and the text the line's heads and stroke are read from.
    fn link(&mut self) -> Result<(String, &'a str), Invalid> {
        if self.peek() == Kind::Link {
            return Ok((String::new(), self.advance()));
        }
        self.expect(Kind::StartLink)?;
        self.expect(Kind::LinkLabel)?;
        let label = self.expect(Kind::Str)?.to_owned();
        Ok((label, self.expect(Kind::Link)?))
    }
}

#[cfg(test)]
mod tests {
    use super::super::db::Head;
    use super::super::lexer::tokens;
    use super::*;

    fn statements(text: &str) -> Result<Vec<Statement>, Invalid> {
        parse(text, &tokens(text)?)
    }

    #[test]
    fn a_link_with_a_label_reads_its_heads_from_its_last_part() {
        let read = statements("block\n  a:2 <-- \"go\" x--> b(\"B\")\n").unwrap();
        let [Statement::Edge { from, to, label, arrow }] = read.as_slice() else { panic!("not one edge: {read:?}") };

        assert_eq!((from.width, to.shape, label.as_str()), (1, Shape::Round, "go"));
        assert_eq!((from.id.as_str(), arrow.start, arrow.end), ("a", Some(Head::Cross), Some(Head::Point)));
    }

    #[test]
    fn composites_nest_and_close_in_order() {
        let read = statements("block\n  block:g[\"G\"]:2\n    block\n      a\n    end\n  end\n").unwrap();

        assert!(matches!(read[0], Statement::Open(Some(Node { width: 2, .. }))));
        assert_eq!(read[1..], [Statement::Open(None), Statement::Block(Node::named("a")), Statement::Close, Statement::Close]);
    }

    #[test]
    fn an_empty_document_is_refused() {
        for text in ["block\n", "block\n  block\n  end\n", "block\n  block:a\n  end\n"] {
            assert!(statements(text).is_err(), "{text:?}");
        }
    }

    #[test]
    fn a_link_after_a_link_and_a_width_after_a_link_are_refused() {
        assert!(matches!(statements("block\n  a --> b --> c\n"), Err(Invalid::Unexpected { line: 2, .. })));
        assert!(matches!(statements("block\n  a --> b:2\n"), Err(Invalid::Unexpected { line: 2, .. })));
    }

    #[test]
    fn a_block_arrow_needs_a_direction() {
        assert!(statements("block\n  a<[\"go\"]>()\n").is_err());
    }
}
