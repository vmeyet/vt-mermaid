//! Mermaid's gantt grammar (`gantt.jison`): the header, then statements handed to the db in the order written.

use std::iter::Peekable;

use super::Invalid;
use super::db::Statement;
use super::lexer::{Kind, Token};
use crate::source::cursor::Unexpected;
use crate::source::lexer::line_of;

/// The statements of `tokens`, read from `text`; accessibility and `click` statements are read and left out.
pub(super) fn parse(text: &str, tokens: &[Token]) -> Result<Vec<Statement>, Invalid> {
    let mut tokens = tokens.iter().copied().peekable();
    let header = next(text, &mut tokens);
    if header.kind != Kind::Gantt {
        return Err(unexpected(text, header));
    }
    let mut statements = Vec::new();
    loop {
        let token = next(text, &mut tokens);
        let written = || text[token.start..token.end].to_owned();
        match token.kind {
            Kind::Newline | Kind::AccDescrMultilineValue => {}
            Kind::Setting(setting) => statements.push(Statement::Setting(setting, written())),
            Kind::InclusiveEndDates => statements.push(Statement::InclusiveEndDates),
            Kind::TopAxis => return Err(Invalid::TopAxis { line: line_of(text, token.start) }),
            Kind::Weekday(weekday) => statements.push(Statement::Weekday(weekday)),
            Kind::Weekend(weekend) => statements.push(Statement::Weekend(weekend)),
            Kind::Title => statements.push(Statement::Title(written())),
            Kind::Section => statements.push(Statement::Section(written())),
            Kind::AccTitle => {
                expect(text, &mut tokens, Kind::AccTitleValue)?;
            }
            Kind::AccDescr => {
                expect(text, &mut tokens, Kind::AccDescrValue)?;
            }
            Kind::TaskText => {
                let data = expect(text, &mut tokens, Kind::TaskData)?;
                statements.push(Statement::Task { name: written(), data: text[data.start..data.end].to_owned() });
            }
            Kind::Click => click(text, &mut tokens)?,
            Kind::Eof => return Ok(statements),
            _ => return Err(unexpected(text, token)),
        }
    }
}

/// The rest of a `click` statement: `call` then `href`, or `href` then `call`, each optional after the first.
fn click(text: &str, tokens: &mut Peekable<impl Iterator<Item = Token>>) -> Result<(), Invalid> {
    let mut take = |kind: Kind| tokens.next_if(|token| token.kind == kind).is_some();
    if take(Kind::CallbackName) {
        take(Kind::CallbackArgs);
        take(Kind::Href);
        return Ok(());
    }
    if take(Kind::Href) {
        if take(Kind::CallbackName) {
            take(Kind::CallbackArgs);
        }
        return Ok(());
    }
    Err(unexpected(text, next(text, tokens)))
}

fn expect(text: &str, tokens: &mut impl Iterator<Item = Token>, kind: Kind) -> Result<Token, Invalid> {
    let token = next(text, tokens);
    if token.kind == kind { Ok(token) } else { Err(unexpected(text, token)) }
}

/// The next token, `Finished` past the last.
fn next(text: &str, tokens: &mut impl Iterator<Item = Token>) -> Token {
    tokens.next().unwrap_or_else(|| Token::finished(text))
}

fn unexpected(text: &str, token: Token) -> Invalid {
    let found = if matches!(token.kind, Kind::Eof | Kind::Finished) {
        "end of text".to_owned()
    } else {
        format!("{:?}", &text[token.start..token.end])
    };
    Invalid::Unexpected(Unexpected { line: line_of(text, token.start), found })
}

#[cfg(test)]
mod tests {
    use super::super::lexer::{Setting, Weekday, tokens};
    use super::*;
    use crate::gantt::time::Weekend;

    fn statements(text: &str) -> Result<Vec<Statement>, Invalid> {
        parse(text, &tokens(text))
    }

    fn task(name: &str, data: &str) -> Statement {
        Statement::Task { name: name.to_owned(), data: data.to_owned() }
    }

    #[test]
    fn statements_are_handed_over_in_the_order_written() {
        let source =
            "gantt\n  title T\n  dateFormat YYYY\n  inclusiveEndDates\n  weekday monday\n  weekend friday\n  section S\n  a : 1d\n";

        assert_eq!(
            statements(source),
            Ok(vec![
                Statement::Title("T".to_owned()),
                Statement::Setting(Setting::DateFormat, "YYYY".to_owned()),
                Statement::InclusiveEndDates,
                Statement::Weekday(Weekday::Monday),
                Statement::Weekend(Weekend::Friday),
                Statement::Section("S".to_owned()),
                task("a ", " 1d"),
            ])
        );
    }

    #[test]
    fn statements_need_no_line_end_between_them() {
        assert_eq!(statements("gantt a : 1d; b : 2d\n"), Ok(vec![task("a ", " 1d"), task("; b ", " 2d")]));
    }

    #[test]
    fn accessibility_and_click_statements_are_read_and_left_out() {
        let source = "gantt\n  accTitle: a\n  accDescr: b\n  accDescr {\n    c\n  }\n  click a href \"x\" call f()\n  click b call g(1) href \"y\"\n";

        assert_eq!(statements(source), Ok(Vec::new()));
    }

    #[test]
    fn a_click_without_href_or_call_is_refused() {
        assert_eq!(statements("gantt\n  click a\n"), Err(Invalid::Unexpected(Unexpected { line: 3, found: "end of text".to_owned() })));
    }

    #[test]
    fn a_tasks_name_needs_its_data() {
        assert_eq!(statements("gantt\n  a\n  b : 1d\n"), Err(Invalid::Unexpected(Unexpected { line: 2, found: "\"\\n\"".to_owned() })));
        assert_eq!(statements("gantt\n  a :\n"), Err(Invalid::Unexpected(Unexpected { line: 2, found: "\":\"".to_owned() })));
    }

    #[test]
    fn top_axis_is_refused_as_mermaid_fails_on_it() {
        assert_eq!(statements("gantt\n  topAxis\n"), Err(Invalid::TopAxis { line: 2 }));
    }

    #[test]
    fn a_header_is_needed_first_and_only_there() {
        assert_eq!(statements("a : 1d\n"), Err(Invalid::Unexpected(Unexpected { line: 1, found: "\"a \"".to_owned() })));
        assert_eq!(statements("gantt\n  gantt\n"), Err(Invalid::Unexpected(Unexpected { line: 2, found: "\"gantt\"".to_owned() })));
    }

    #[test]
    fn an_unclosed_multiline_description_is_refused_at_the_end_of_the_text() {
        assert_eq!(
            statements("gantt\n  accDescr { open\n"),
            Err(Invalid::Unexpected(Unexpected { line: 3, found: "end of text".to_owned() }))
        );
    }
}
