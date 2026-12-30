//! Mermaid's pie grammar (`pie.langium`), read top-down as its parser reads it, each value converted as its value
//! converter does.
//!
//! Each statement ends at a line end, or at the end of the text; the first may share the header's line.

use super::Invalid;
use super::db::{Slice, Statements};
use super::lexer::{Kind, Token};
use crate::source::cursor::Cursor;
use crate::source::lexer::langium::{title_text, unquoted};

/// The statements of `tokens`, read from `text`; accessibility statements are read and left out.
pub(super) fn parse(text: &str, tokens: &[Token]) -> Result<Statements, Invalid> {
    let mut cursor = Cursor::new(text, tokens);
    let mut statements = Statements::default();
    cursor.skip_newlines();
    cursor.expect(Kind::Header)?;
    statements.show_data = cursor.optional(Kind::ShowData).is_some();
    loop {
        match cursor.peek() {
            Kind::Finished => return Ok(statements),
            Kind::Newline => cursor.skip_newlines(),
            Kind::Caption => {
                if let Some(title) = title_text(cursor.advance()) {
                    statements.title = Some(title);
                }
                cursor.end_of_line()?;
            }
            _ => statements.slices.push(slice(&mut cursor)?),
        }
    }
}

/// `STRING ':' NUMBER_PIE EOL`.
fn slice(cursor: &mut Cursor<'_, Kind>) -> Result<Slice, Invalid> {
    let label = unquoted(cursor.expect(Kind::Str)?);
    cursor.expect(Kind::Colon)?;
    let value = number(cursor.expect(Kind::Number)?);
    cursor.end_of_line()?;
    Ok(Slice { label, value })
}

/// JavaScript's `Number` on a `NUMBER_PIE`: infinite past the largest one.
fn number(digits: &str) -> f64 {
    digits.parse().unwrap_or(f64::NAN)
}

#[cfg(test)]
mod tests {
    use super::super::lexer::tokens;
    use super::*;
    use crate::source::cursor::Unexpected;

    fn statements(text: &str) -> Result<Statements, Invalid> {
        parse(text, &tokens(text)?)
    }

    fn refused(text: &str) -> Unexpected {
        match statements(text) {
            Err(Invalid::Unexpected(unexpected)) => unexpected,
            other => panic!("{text:?}: {other:?}"),
        }
    }

    #[test]
    fn the_header_takes_show_data_then_a_title_or_a_slice_on_its_line() {
        assert_eq!(statements("\n\npie"), Ok(Statements::default()));
        assert!(statements("pie showData").unwrap().show_data);
        assert_eq!(statements("pie showData title  A  pie \n").unwrap().title.as_deref(), Some("A pie"));
        assert_eq!(statements("pie \"a\": 1").unwrap().slices, [Slice { label: "a".to_owned(), value: 1.0 }]);
    }

    #[test]
    fn show_data_stands_on_the_header_s_line_before_anything_else() {
        assert_eq!(refused("pie\nshowData"), Unexpected { line: 2, found: "\"showData\"".to_owned() });
        assert_eq!(refused("pie title a\n showData").line, 2);
    }

    #[test]
    fn a_label_is_in_double_or_single_quotes_its_escapes_read_and_its_spaces_kept() {
        let labels = statements("pie\n 'it\\'s': 1\n \" a : b \": 2\n \"\": 3").unwrap().slices;

        assert_eq!(labels.iter().map(|slice| slice.label.as_str()).collect::<Vec<_>>(), ["it's", " a : b ", ""]);
    }

    #[test]
    fn a_value_is_the_nearest_number_and_infinite_past_the_largest() {
        let source = format!("pie\n \"a\": 05.50\n \"b\": -2\n \"c\": 1{}", "0".repeat(400));

        assert_eq!(statements(&source).unwrap().slices.iter().map(|slice| slice.value).collect::<Vec<_>>(), [5.5, -2.0, f64::INFINITY]);
    }

    #[test]
    fn the_last_title_counts_an_empty_one_included_and_accessibility_captions_are_no_title() {
        assert_eq!(statements("pie title a\n title b\n accTitle: c\n accDescr {\n d\n }\n").unwrap().title.as_deref(), Some("b"));
        assert_eq!(statements("pie title a\n title\n").unwrap().title.as_deref(), Some(""));
    }

    #[test]
    fn a_slice_is_a_label_a_colon_and_a_number_and_ends_its_line() {
        for (text, found) in [
            ("pie \"a\" 1", "\"1\""),
            ("pie \"a\":", "end of text"),
            ("pie \"a\":\n1", "line end"),
            ("pie \"a\": 1 \"b\": 2", "\"\\\"b\\\"\""),
            ("pie \"a\": 05", "\"5\""),
        ] {
            assert_eq!(refused(text), Unexpected { line: 1, found: found.to_owned() }, "{text:?}");
        }
    }
}
