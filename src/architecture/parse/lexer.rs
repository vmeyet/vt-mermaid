//! Mermaid's architecture lexer, as Langium builds it from `architecture.langium`: its token types in its order, the
//! first that matches winning.
//!
//! A keyword followed by more of an id is that id, but a side (`L`, `R`, `T`, `B`) never is: `Bus` reads as the side
//! `B`, then the id `us`.
//! Spaces and comments are skipped; line ends are tokens, as statements end at one.

use super::Invalid;
use crate::source::{is_space, is_word};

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

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct Token {
    pub(super) kind: Kind,
    pub(super) start: usize,
    pub(super) end: usize,
}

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

pub(super) fn line_of(text: &str, at: usize) -> usize {
    text[..at].matches('\n').count() + 1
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
    let blank = until(rest, |char| !matches!(char, ' ' | '\t'));
    if blank > 0 {
        return Some((blank, None));
    }
    if rest.starts_with("%%") {
        return Some((until(rest, |char| matches!(char, '\n' | '\r')), None));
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

/// `accDescr` then `:` and the rest of its line or `{…}`, `accTitle:` and the rest of its line, or `title`, alone or
/// with the rest of its line; a line's rest ends before a comment.
fn caption(rest: &str) -> Option<usize> {
    let taken = |after: &str| rest.len() - after.len();
    if let Some(after) = rest.strip_prefix("accDescr") {
        if let Some(length) = colon_line(after) {
            return Some(taken(after) + length);
        }
        let body = after.trim_start_matches(is_space).strip_prefix('{')?;
        return body.find('}').map(|close| taken(body) + close + 1);
    }
    if let Some(after) = rest.strip_prefix("accTitle") {
        return colon_line(after).map(|length| taken(after) + length);
    }
    let after = rest.strip_prefix("title")?;
    Some(taken(after) + if after.starts_with([' ', '\t']) { 1 + line_rest(&after[1..]) } else { 0 })
}

/// `[\t ]*:` and the rest of its line.
fn colon_line(text: &str) -> Option<usize> {
    let after = text.trim_start_matches([' ', '\t']).strip_prefix(':')?;
    Some(text.len() - after.len() + line_rest(after))
}

/// Bytes up to the line's end or its first `%%`.
fn line_rest(text: &str) -> usize {
    let line = until(text, |char| matches!(char, '\n' | '\r'));
    text[..line].find("%%").unwrap_or(line)
}

/// `"([^"\\]|\\.)*"` or the same in single quotes: a backslash escapes any character but a line end.
fn string(rest: &str) -> Option<usize> {
    let quote = rest.chars().next().filter(|char| matches!(char, '"' | '\''))?;
    let mut chars = rest.char_indices().skip(1);
    while let Some((at, char)) = chars.next() {
        match char {
            '\\' => {
                chars.next().filter(|(_, escaped)| !matches!(escaped, '\n' | '\r' | '\u{2028}' | '\u{2029}'))?;
            }
            _ if char == quote => return Some(at + 1),
            _ => {}
        }
    }
    None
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

/// Bytes before the first character matching `stop`, or the whole text.
fn until(text: &str, stop: impl Fn(char) -> bool) -> usize {
    text.find(stop).unwrap_or(text.len())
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
