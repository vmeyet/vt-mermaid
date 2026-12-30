//! Mermaid's journey grammar (`journey.jison`): the header, then statements, handed to the db in the order written.

use super::db::Statement;
use super::lexer::{Kind, Token};
use crate::source::cursor::{Cursor, Unexpected};

/// The statements of `tokens`, read from `text`; accessibility statements are read and left out.
pub(super) fn parse(text: &str, tokens: &[Token]) -> Result<Vec<Statement>, Unexpected> {
    let mut cursor = Cursor::new(text, tokens);
    cursor.expect(Kind::Journey)?;
    let mut statements = Vec::new();
    loop {
        match cursor.peek() {
            Kind::Eof => return Ok(statements),
            Kind::Newline | Kind::AccDescrMultilineValue => {
                cursor.advance();
            }
            Kind::AccTitle => {
                cursor.advance();
                cursor.expect(Kind::AccTitleValue)?;
            }
            Kind::AccDescr => {
                cursor.advance();
                cursor.expect(Kind::AccDescrValue)?;
            }
            Kind::Title => statements.push(Statement::Title(cursor.advance().to_owned())),
            Kind::Section => statements.push(Statement::Section(cursor.advance().to_owned())),
            Kind::TaskName => {
                let name = cursor.advance().to_owned();
                let data = cursor.expect(Kind::TaskData)?.to_owned();
                statements.push(Statement::Task { name, data });
            }
            Kind::Journey | Kind::AccTitleValue | Kind::AccDescrValue | Kind::TaskData | Kind::Invalid | Kind::Finished => {
                return Err(cursor.unexpected());
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::lexer::tokens;
    use super::*;

    fn statements(text: &str) -> Result<Vec<Statement>, Unexpected> {
        parse(text, &tokens(text))
    }

    fn unexpected(line: usize, found: &str) -> Result<Vec<Statement>, Unexpected> {
        Err(Unexpected { line, found: found.to_owned() })
    }

    fn task(name: &str, data: &str) -> Statement {
        Statement::Task { name: name.to_owned(), data: data.to_owned() }
    }

    #[test]
    fn statements_are_handed_over_in_the_order_written() {
        assert_eq!(
            statements("journey\n  title T\n  section S\n  a: 5: Me\n  b: 3\n"),
            Ok(vec![Statement::Title("T".to_owned()), Statement::Section("S".to_owned()), task("a", " 5: Me"), task("b", " 3")])
        );
    }

    #[test]
    fn accessibility_statements_are_read_and_left_out() {
        assert_eq!(statements("journey\n  accTitle: a\n  accDescr: b\n  accDescr {\n    c\n  }\n  a: 5\n"), Ok(vec![task("a", " 5")]));
    }

    #[test]
    fn a_statement_may_follow_another_on_its_line() {
        assert_eq!(statements("journey accDescr {} a: 5\n"), Ok(vec![task("a", " 5")]));
    }

    #[test]
    fn a_header_is_needed_first_and_only_there() {
        assert_eq!(statements("journeys\n"), unexpected(1, "\"journeys\""));
        assert_eq!(statements("journey\n  journey home: 5\n"), unexpected(2, "\"journey\""));
    }

    #[test]
    fn a_task_without_a_colon_then_something_is_refused() {
        assert_eq!(statements("journey\n  Make tea\n"), unexpected(2, "line end"));
        assert_eq!(statements("journey\n  Make tea:\n"), unexpected(2, "\":\""));
        assert_eq!(statements("journey\n  : 5: Me\n"), unexpected(2, "\" 5: Me\""));
    }

    #[test]
    fn a_semicolon_is_refused() {
        assert_eq!(statements("journey\n  Make tea: 5: Me;\n"), unexpected(2, "\";\""));
    }

    #[test]
    fn an_unclosed_multiline_description_is_refused_at_the_end_of_the_text() {
        assert_eq!(statements("journey\n  accDescr { open\n"), unexpected(3, "end of text"));
    }
}
