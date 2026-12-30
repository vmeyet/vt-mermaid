//! Mermaid's mindmap grammar (`mindmap.jison`), read top-down: accepting what its LALR parser accepts, each statement in
//! the order written.

use super::Invalid;
use super::db::{Shape, Statement};
use super::lexer::{Kind, Token};
use crate::source::cursor::Cursor;

/// The statements of `tokens`, read from `text`; blank lines and comments are read and left out.
pub(super) fn parse(text: &str, tokens: &[Token]) -> Result<Vec<Statement>, Invalid> {
    let mut parser = Parser { cursor: Cursor::new(text, tokens) };
    parser.mindmap()
}

#[derive(Debug)]
struct Parser<'a> {
    cursor: Cursor<'a, Kind>,
}

impl Parser<'_> {
    /// `spaceLines? MINDMAP NL? (statement stop)+`.
    fn mindmap(&mut self) -> Result<Vec<Statement>, Invalid> {
        if self.cursor.optional(Kind::SpaceLine).is_some() {
            self.skip(&[Kind::SpaceLine, Kind::Newline]);
        }
        self.cursor.expect(Kind::Mindmap)?;
        self.cursor.optional(Kind::Newline);
        let mut statements = Vec::new();
        loop {
            statements.extend(self.statement()?);
            self.stop()?;
            if self.cursor.peek() == Kind::End {
                return Ok(statements);
            }
        }
    }

    /// A topic, an icon or a class, indented or not; none for a blank line or an indent alone.
    fn statement(&mut self) -> Result<Option<Statement>, Invalid> {
        if self.cursor.optional(Kind::SpaceLine).is_some() {
            return Ok(None);
        }
        let spaces = self.cursor.optional(Kind::SpaceList);
        let indent = spaces.map_or(0, |spaces| spaces.chars().count());
        match self.cursor.peek() {
            Kind::TopicId | Kind::TopicStart => self.topic(indent).map(Some),
            Kind::Icon => Ok(Some(Statement::Icon(self.cursor.advance().to_owned()))),
            Kind::Class => Ok(Some(Statement::Class(self.cursor.advance().to_owned()))),
            _ if spaces.is_some() => Ok(None),
            _ => Err(self.cursor.unexpected().into()),
        }
    }

    /// `NODE_ID`, `NODE_ID NODE_DSTART NODE_DESCR NODE_DEND`, or the last three alone, whose text is the id too.
    fn topic(&mut self, indent: usize) -> Result<Statement, Invalid> {
        let id = self.cursor.optional(Kind::TopicId);
        if let Some(id) = id.filter(|_| self.cursor.peek() != Kind::TopicStart) {
            return Ok(Statement::Topic { indent, id: id.to_owned(), text: id.to_owned(), shape: Shape::Plain });
        }
        let start = self.cursor.expect(Kind::TopicStart)?;
        let text = self.cursor.expect(Kind::TopicText)?;
        let end = self.cursor.expect(Kind::TopicEnd)?;
        Ok(Statement::Topic { indent, id: id.unwrap_or(text).to_owned(), text: text.to_owned(), shape: Shape::between(start, end) })
    }

    /// What ends a statement: a line end, blank lines or the end of the text, then any line end left.
    fn stop(&mut self) -> Result<(), Invalid> {
        if !matches!(self.cursor.peek(), Kind::Newline | Kind::Eof | Kind::SpaceLine) {
            return Err(self.cursor.unexpected().into());
        }
        self.cursor.advance();
        self.skip(&[Kind::Newline, Kind::Eof]);
        Ok(())
    }

    fn skip(&mut self, kinds: &[Kind]) {
        while kinds.contains(&self.cursor.peek()) {
            self.cursor.advance();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::lexer::tokens;
    use super::*;

    fn read(text: &str) -> Result<Vec<Statement>, Invalid> {
        parse(text, &tokens(text)?)
    }

    fn topic(indent: usize, id: &str, text: &str, shape: Shape) -> Statement {
        Statement::Topic { indent, id: id.to_owned(), text: text.to_owned(), shape }
    }

    #[test]
    fn a_topic_is_an_id_an_id_and_an_outline_or_an_outline_alone() {
        assert_eq!(
            read("mindmap\na\n b[c]\n  (d)\n"),
            Ok(vec![topic(0, "a", "a", Shape::Plain), topic(1, "b", "c", Shape::Square), topic(2, "d", "d", Shape::Rounded)])
        );
    }

    #[test]
    fn an_icon_and_a_class_are_statements_of_their_own() {
        assert_eq!(
            read("mindmap\n  a\n  ::icon(fa fa-x)\n  :::big red\n"),
            Ok(vec![topic(2, "a", "a", Shape::Plain), Statement::Icon("fa fa-x".to_owned()), Statement::Class("big red".to_owned())])
        );
        assert!(read("mindmap\n  a[b]::icon(x)\n").is_err());
    }

    #[test]
    fn blank_lines_end_a_statement_and_comments_are_left_out() {
        assert_eq!(read("mindmap\na\n\n\n b\n%% c\n"), Ok(vec![topic(0, "a", "a", Shape::Plain), topic(1, "b", "b", Shape::Plain)]));
    }

    /// The blank lines are a statement, and nothing ends it.
    #[test]
    fn a_topic_after_blank_lines_under_the_header_is_refused() {
        assert_eq!(read("mindmap\n\n a\n").unwrap_err().to_string(), "unexpected \" \" on line 3");
        assert_eq!(read("mindmap\n\n\n"), Ok(Vec::new()));
    }

    #[test]
    fn a_header_alone_is_refused_at_the_end_of_the_text() {
        assert_eq!(read("mindmap\n").unwrap_err().to_string(), "unexpected end of text on line 2");
    }

    #[test]
    fn an_outline_empty_or_left_open_is_refused() {
        assert!(read("mindmap\na[]\n").is_err());
        assert!(read("mindmap\na[b\n").is_err());
    }
}
