//! Mermaid's architecture lexer, as Langium builds it from `architecture.langium`: its token types in its order, the
//! first that matches winning.
//!
//! A keyword followed by more of an id is that id, but a side (`L`, `R`, `T`, `B`) never is: `Bus` reads as the side
//! `B`, then the id `us`.
//! Spaces and comments are skipped; line ends are tokens, as statements end at one.

use super::Invalid;
use crate::source::cursor::{self, TokenKind};
use crate::source::is_word;
use crate::source::lexer::langium::{self, LineKind, blanks, caption, comment, string};
use crate::source::lexer::{line_of, until};

/// A token kind, named after the grammar's.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Kind {
    /// `architecture-beta`.
    Header,
    Group,
    Service,
    Junction,
    Align,
    Row,
    Column,
    In,
    Colon,
    /// `--`, an edge's line without a title.
    Line,
    /// `-`, before and after an edge's title.
    Dash,
    /// `L`, `R`, `T` or `B`: the side of a node an edge joins.
    Side(Side),
    /// `{group}`: the edge joins the group holding the node instead.
    GroupEdge,
    /// `<` or `>`: an arrow at that end.
    Into,
    /// A `title`, `accTitle` or `accDescr` statement, which the grammar takes alike.
    Caption,
    /// A quoted string, a service's icon text.
    Str,
    Id,
    Newline,
    /// `(name)`.
    Icon,
    /// `[text]`.
    Title,
    /// The end of the tokens, after which the parser reads nothing.
    Finished,
}

/// A side of a node.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(in crate::architecture) enum Side {
    Left,
    Right,
    Top,
    Bottom,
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

/// The keywords, longest first, as Langium orders them.
const KEYWORDS: [(&str, Kind); 11] = [
    ("architecture-beta", Kind::Header),
    ("junction", Kind::Junction),
    ("service", Kind::Service),
    ("column", Kind::Column),
    ("group", Kind::Group),
    ("align", Kind::Align),
    ("row", Kind::Row),
    ("--", Kind::Line),
    ("in", Kind::In),
    (":", Kind::Colon),
    ("-", Kind::Dash),
];
const SIDES: [(char, Side); 4] = [('L', Side::Left), ('R', Side::Right), ('T', Side::Top), ('B', Side::Bottom)];

/// Every token of `text`, ending with one `Finished`; text no token type matches is an error.
pub(super) fn tokens(text: &str) -> Result<Vec<Token>, Invalid> {
    let mut position = 0;
    let mut tokens = Vec::new();
    while position < text.len() {
        let (length, kind) = token(&text[position..]).ok_or_else(|| Invalid::Unrecognized { line: line_of(text, position) })?;
        tokens.extend(kind.map(|kind| Token { kind, start: position, end: position + length }));
        position += length;
    }
    tokens.push(Token { kind: Kind::Finished, start: text.len(), end: text.len() });
    Ok(tokens)
}

/// The bytes the first matching token type takes at the start of `rest`, and its kind; none for skipped text.
fn token(rest: &str) -> Option<(usize, Option<Kind>)> {
    if let Some(&(word, kind)) = KEYWORDS.iter().find(|(word, _)| rest.starts_with(word)) {
        let id = id(rest);
        return Some(if id > word.len() { (id, Some(Kind::Id)) } else { (word.len(), Some(kind)) });
    }
    let first = rest.chars().next()?;
    if let Some(&(_, side)) = SIDES.iter().find(|(letter, _)| *letter == first) {
        return Some((1, Some(Kind::Side(side))));
    }
    if rest.starts_with("{group}") {
        return Some((7, Some(Kind::GroupEdge)));
    }
    if matches!(first, '<' | '>') {
        return Some((1, Some(Kind::Into)));
    }
    if let Some(length) = caption(rest) {
        return Some((length, Some(Kind::Caption)));
    }
    if let Some(length) = string(rest) {
        return Some((length, Some(Kind::Str)));
    }
    let id = id(rest);
    if id > 0 {
        return Some((id, Some(Kind::Id)));
    }
    if first == '\n' {
        return Some((1, Some(Kind::Newline)));
    }
    if let Some(length) = blanks(rest).or_else(|| comment(rest)) {
        return Some((length, None));
    }
    icon(rest).map(|length| (length, Some(Kind::Icon))).or_else(|| title(rest).map(|length| (length, Some(Kind::Title))))
}

/// `[\w]([-\w]*\w)?`.
fn id(rest: &str) -> usize {
    if !rest.starts_with(is_word) {
        return 0;
    }
    rest[..until(rest, |char| !is_word(char) && char != '-')].trim_end_matches('-').len()
}

/// `\([\w-:]+\)`.
fn icon(rest: &str) -> Option<usize> {
    let name = until(rest.strip_prefix('(')?, |char| !is_word(char) && !matches!(char, '-' | ':'));
    (name > 0 && rest[1 + name..].starts_with(')')).then_some(name + 2)
}

/// `\[` then a quoted string or text without brackets or line ends, then `\]`.
fn title(rest: &str) -> Option<usize> {
    let inside = rest.strip_prefix('[')?;
    if let Some(quoted) = string(inside).filter(|&length| inside[length..].starts_with(']')) {
        return Some(quoted + 2);
    }
    let text = until(inside, |char| matches!(char, '[' | ']' | '\r' | '\n'));
    (text > 0 && inside[text..].starts_with(']')).then_some(text + 2)
}

#[cfg(test)]
mod tests {
    use super::*;

    use Kind as K;

    fn texts(text: &str) -> Vec<(Kind, &str)> {
        tokens(text).unwrap().into_iter().map(|token| (token.kind, &text[token.start..token.end])).collect()
    }

    #[test]
    fn spaces_and_comments_are_skipped_and_line_ends_kept() {
        assert_eq!(
            texts("architecture-beta %% a\n  service a\n"),
            [
                (K::Header, "architecture-beta"),
                (K::Newline, "\n"),
                (K::Service, "service"),
                (K::Id, "a"),
                (K::Newline, "\n"),
                (K::Finished, "")
            ]
        );
    }

    #[test]
    fn a_service_reads_its_icon_title_and_group() {
        assert_eq!(
            texts("service db(logos:aws-s3)[My DB] in api")[1..6],
            [(K::Id, "db"), (K::Icon, "(logos:aws-s3)"), (K::Title, "[My DB]"), (K::In, "in"), (K::Id, "api")]
        );
        assert_eq!(texts("service a \"T\"")[2], (K::Str, "\"T\""));
    }

    #[test]
    fn an_edge_reads_its_ends_sides_arrows_and_title() {
        assert_eq!(
            texts("a{group}:R <-[x]-> L:b")[..11],
            [
                (K::Id, "a"),
                (K::GroupEdge, "{group}"),
                (K::Colon, ":"),
                (K::Side(Side::Right), "R"),
                (K::Into, "<"),
                (K::Dash, "-"),
                (K::Title, "[x]"),
                (K::Dash, "-"),
                (K::Into, ">"),
                (K::Side(Side::Left), "L"),
                (K::Colon, ":")
            ]
        );
        assert_eq!(texts("a:B -- T:b")[3], (K::Line, "--"));
    }

    #[test]
    fn a_keyword_followed_by_more_of_an_id_is_that_id() {
        assert_eq!(
            texts("rowspan in-a in- columnar")[..5],
            [(K::Id, "rowspan"), (K::Id, "in-a"), (K::In, "in"), (K::Dash, "-"), (K::Id, "columnar")]
        );
    }

    #[test]
    fn a_capital_side_letter_is_a_side_even_at_the_start_of_an_id() {
        assert_eq!(texts("Bus 1Left")[..3], [(K::Side(Side::Bottom), "B"), (K::Id, "us"), (K::Id, "1Left")]);
    }

    #[test]
    fn a_caption_runs_to_its_line_end_or_a_comment_and_a_description_in_braces_over_lines() {
        assert_eq!(texts("title My  diagram %% c")[0], (K::Caption, "title My  diagram "));
        assert_eq!(texts("accTitle : a")[0], (K::Caption, "accTitle : a"));
        assert_eq!(texts("accDescr {\n  a\n}")[0], (K::Caption, "accDescr {\n  a\n}"));
        assert_eq!(texts("titled")[..2], [(K::Caption, "title"), (K::Id, "d")]);
    }

    #[test]
    fn a_title_is_a_quoted_string_or_text_without_brackets() {
        assert_eq!(texts("[\"a ] b\"]")[0], (K::Title, "[\"a ] b\"]"));
        assert_eq!(texts("[\"a\" b]")[0], (K::Title, "[\"a\" b]"));
        assert_eq!(texts("[你好]")[0], (K::Title, "[你好]"));
    }

    #[test]
    fn a_string_escapes_any_character_but_a_line_end() {
        assert_eq!(texts("'it\\'s'")[0], (K::Str, "'it\\'s'"));
        assert_eq!(tokens("\"a\\\nb\""), Err(Invalid::Unrecognized { line: 1 }));
    }

    #[test]
    fn text_no_token_type_reads_is_unrecognized() {
        for text in ["a[]", "a()", "a{", "a\u{a0}b", "a = b"] {
            assert!(matches!(tokens(text), Err(Invalid::Unrecognized { line: 1 })), "{text:?}");
        }
    }
}
