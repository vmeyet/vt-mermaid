//! Mermaid's timeline grammar (`timeline.jison`): the header, then statements of one token each, handed to the db in
//! the order written.

use super::Invalid;
use super::db::Statement;
use super::lexer::{Kind, Token};
use crate::source::cursor::Unexpected;
use crate::source::lexer::line_of;

/// The statements of `tokens`, read from `text`; accessibility statements are read and left out.
pub(super) fn parse(text: &str, tokens: &[Token]) -> Result<Vec<Statement>, Invalid> {
    let end = Token { kind: Kind::Finished, start: text.len(), end: text.len() };
    let mut tokens = tokens.iter().copied();
    let mut next = || tokens.next().unwrap_or(end);
    let header = next();
    let Kind::Header(direction) = header.kind else { return Err(unexpected(text, header)) };
    let mut statements = vec![Statement::Direction(direction)];
    loop {
        let token = next();
        let written = || text[token.start..token.end].to_owned();
        match token.kind {
            Kind::Newline | Kind::AccTitle | Kind::AccTitleValue | Kind::AccDescr | Kind::AccDescrValue | Kind::AccDescrMultilineValue => {}
            Kind::Title => statements.push(Statement::Title(written())),
            Kind::Section => statements.push(Statement::Section(written())),
            Kind::Period => statements.push(Statement::Period(written())),
            Kind::Event => statements.push(Statement::Event(written())),
            Kind::Eof => return Ok(statements),
            Kind::Header(_) | Kind::Invalid | Kind::Finished => return Err(unexpected(text, token)),
        }
    }
}

fn unexpected(text: &str, token: Token) -> Invalid {
    let found = if token.kind == Kind::Finished { "end of text".to_owned() } else { format!("{:?}", &text[token.start..token.end]) };
    Invalid::Unexpected(Unexpected { line: line_of(text, token.start), found })
}

#[cfg(test)]
mod tests {
    use super::super::lexer::{Direction, tokens};
    use super::*;

    fn statements(text: &str) -> Result<Vec<Statement>, Invalid> {
        parse(text, &tokens(text))
    }

    #[test]
    fn statements_are_handed_over_in_the_order_written() {
        assert_eq!(
            statements("timeline TD\n  title T\n  section S\n  2002 : a : b\n       : c\n"),
            Ok(vec![
                Statement::Direction(Direction::TopDown),
                Statement::Title(String::from("T")),
                Statement::Section(String::from("S")),
                Statement::Period(String::from("2002 ")),
                Statement::Event(String::from("a ")),
                Statement::Event(String::from("b")),
                Statement::Event(String::from("c")),
            ])
        );
    }

    #[test]
    fn accessibility_statements_are_read_and_left_out() {
        let read = statements("timeline\n  accTitle: a\n  accDescr: b\n  accDescr {\n    c\n  }\n  2002\n");

        assert_eq!(read, Ok(vec![Statement::Direction(Direction::LeftRight), Statement::Period(String::from("2002"))]));
    }

    #[test]
    fn a_header_is_needed_first_and_only_there() {
        assert_eq!(statements("timelines\n  2002\n"), Err(Invalid::Unexpected(Unexpected { line: 1, found: "\"timelines\"".to_owned() })));
        assert_eq!(
            statements("timeline\n  timeline 2002\n"),
            Err(Invalid::Unexpected(Unexpected { line: 2, found: "\"timeline\"".to_owned() }))
        );
    }

    #[test]
    fn a_colon_with_no_event_after_it_is_refused() {
        assert_eq!(statements("timeline\n  2002 :\n"), Err(Invalid::Unexpected(Unexpected { line: 2, found: "\":\"".to_owned() })));
    }

    #[test]
    fn an_unclosed_multiline_description_is_refused_at_the_end_of_the_text() {
        assert_eq!(
            statements("timeline\n  accDescr { open\n"),
            Err(Invalid::Unexpected(Unexpected { line: 3, found: "end of text".to_owned() }))
        );
    }
}
