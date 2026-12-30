//! Mermaid's pie lexer, as Langium builds it from `pie.langium`: its keywords longest first, then its terminals in their
//! order, the first that matches winning.
//!
//! `pie` and `showData` are keywords only before a space, a comment or the end of the text.
//! Spaces, comments, directives and YAML blocks are skipped; line ends are tokens, as statements end at one.

use super::Invalid;
use crate::source::cursor::{self, TokenKind};
use crate::source::lexer::langium::{self, LineKind, Unrecognized, blanks, caption, comment, lone_keyword, newline, string, yaml};
use crate::source::lexer::until;

/// A token kind, named after the grammar's.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Kind {
    /// `pie`.
    Header,
    ShowData,
    Colon,
    /// A slice's value.
    Number,
    /// A `title`, `accTitle` or `accDescr` statement.
    Caption,
    /// A slice's label, in quotes.
    Str,
    Newline,
    /// The end of the tokens, after which the parser reads nothing.
    Finished,
}

impl TokenKind for Kind {
    const FINISHED: Self = Self::Finished;

    fn found(self, text: &str) -> String {
        langium::found(self, text)
    }
}

impl LineKind for Kind {
    const NEWLINE: Self = Self::Newline;
}

pub(super) type Token = cursor::Token<Kind>;

/// A token type: the bytes it takes at the start of a text, if it matches there, and its kind; none when skipped.
type TokenType = (fn(&str) -> Option<usize>, Option<Kind>);

/// The token types in Langium's order; `DIRECTIVE` is tried apart, in [`langium::tokens`].
const TOKEN_TYPES: [TokenType; 10] = [
    (|rest| lone_keyword(rest, "showData"), Some(Kind::ShowData)),
    (|rest| lone_keyword(rest, "pie"), Some(Kind::Header)),
    (|rest| rest.starts_with(':').then_some(1), Some(Kind::Colon)),
    (number, Some(Kind::Number)),
    (caption, Some(Kind::Caption)),
    (string, Some(Kind::Str)),
    (newline, Some(Kind::Newline)),
    (blanks, None),
    (yaml, None),
    (comment, None),
];

/// Every token of `text`, ending with one `Finished`; text no token type matches is an error.
pub(super) fn tokens(text: &str) -> Result<Vec<Token>, Invalid> {
    let token = |rest: &str| TOKEN_TYPES.iter().find_map(|&(matches, kind)| matches(rest).map(|length| (length, kind)));
    langium::tokens(text, token).map_err(|Unrecognized { line }| Invalid::Unrecognized { line })
}

/// `NUMBER_PIE`, `-?[0-9]+\.[0-9]+(?!\.)|-?(0|[1-9][0-9]*)(?!\.)`: no exponent, and no `0` before other digits but in a
/// decimal.
///
/// Before a dot mermaid gives a digit back and reads on from it, which no value ending its line can follow; here such a
/// number is no token, so it is refused all the same.
fn number(rest: &str) -> Option<usize> {
    let digits = |text: &str| until(text, |char| !char.is_ascii_digit());
    let unsigned = rest.strip_prefix('-').unwrap_or(rest);
    let whole = digits(unsigned);
    let fraction = unsigned[whole..].strip_prefix('.').map_or(0, digits);
    let length = match (whole, fraction) {
        (0, _) => return None,
        (_, 1..) => whole + 1 + fraction,
        _ if unsigned.starts_with('0') => 1,
        _ => whole,
    };
    (!unsigned[length..].starts_with('.')).then_some(rest.len() - unsigned.len() + length)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::error::MAX_SOURCE_BYTES;

    use Kind as K;

    fn texts(text: &str) -> Vec<(Kind, &str)> {
        tokens(text).unwrap().into_iter().map(|token| (token.kind, &text[token.start..token.end])).collect()
    }

    #[test]
    fn a_header_a_title_and_a_slice_read_as_their_tokens() {
        assert_eq!(
            texts("pie showData title Pets %% c\n \"Dogs\" : 3.5\n"),
            [
                (K::Header, "pie"),
                (K::ShowData, "showData"),
                (K::Caption, "title Pets "),
                (K::Newline, "\n"),
                (K::Str, "\"Dogs\""),
                (K::Colon, ":"),
                (K::Number, "3.5"),
                (K::Newline, "\n"),
                (K::Finished, "")
            ]
        );
    }

    #[test]
    fn a_keyword_stands_alone_or_before_a_comment() {
        assert_eq!(texts("pie%% c")[0], (K::Header, "pie"));
        for text in ["pies", "pie:", "pie showDatas", "PIE"] {
            assert_eq!(tokens(text), Err(Invalid::Unrecognized { line: 1 }), "{text:?}");
        }
    }

    #[test]
    fn a_number_is_whole_or_decimal_and_may_be_negative() {
        for text in ["0", "7", "120", "-5", "-0", "3.50", "05.5", "-0.25"] {
            assert_eq!(texts(text)[0], (K::Number, text));
        }
        assert_eq!(texts("05")[..2], [(K::Number, "0"), (K::Number, "5")]);
    }

    #[test]
    fn a_number_with_an_exponent_a_sign_plus_or_a_lone_dot_is_unrecognized() {
        for text in ["1e5", "+1", ".5", "5.", "1.2.3", "1,5", "-"] {
            assert_eq!(tokens(text), Err(Invalid::Unrecognized { line: 1 }), "{text:?}");
        }
    }

    #[test]
    fn directives_and_yaml_blocks_are_skipped() {
        assert_eq!(texts("pie %%{x}%%\n---\na: 1\n---\n1"), [(K::Header, "pie"), (K::Number, "1"), (K::Finished, "")]);
    }

    #[test]
    fn unclosed_directives_up_to_the_length_limit_are_read_as_comments() {
        let text = "%%{\n".repeat(MAX_SOURCE_BYTES / 4);

        assert_eq!(tokens(&text).map(|tokens| tokens.len()), Ok(MAX_SOURCE_BYTES / 4 + 1));
    }

    #[test]
    fn a_label_without_quotes_is_unrecognized_on_its_line() {
        assert_eq!(tokens("pie\n Dogs: 3"), Err(Invalid::Unrecognized { line: 2 }));
    }
}
