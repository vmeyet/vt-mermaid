//! Mermaid's timeline lexer (`timeline.jison`): its rules in its order, the first that matches wins, each start
//! condition a [`State`].
//!
//! The rules are case-insensitive, and jison appends `\b` to a rule ending in a word character, so `timeline` is the
//! header and `timelines` a period.
//! A title, a section and an event are their text alone, as the grammar's `substr` leaves it.

use crate::source::is_space;

/// A token kind, named after the grammar's.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Kind {
    Newline,
    /// `timeline`, `timeline LR` or `timeline TD`.
    Header(Direction),
    Title,
    AccTitle,
    AccTitleValue,
    AccDescr,
    AccDescrValue,
    AccDescrMultilineValue,
    Section,
    /// `: ` then an event, which runs to the line end or to a colon followed by a space.
    Event,
    /// Any text up to a `#`, a `:` or a line end.
    Period,
    /// A `:` no event follows, which the grammar never takes.
    Invalid,
    /// The grammar's `EOF`, given once the lexer reaches the end of the text outside an accessibility statement.
    Eof,
    /// The end of the tokens, after which the parser reads nothing.
    Finished,
}

/// The way a timeline's periods follow each other.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(in crate::timeline) enum Direction {
    LeftRight,
    TopDown,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct Token {
    pub(super) kind: Kind,
    pub(super) start: usize,
    pub(super) end: usize,
}

/// A start condition of the lexer.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum State {
    Initial,
    AccTitle,
    AccDescr,
    AccDescrMultiline,
}

/// A rule that matched: how far it goes, where its token's text starts in it, the token it gives if any, and the
/// state it leaves the lexer in.
#[derive(Debug, Clone, Copy)]
struct Matched {
    length: usize,
    text_start: usize,
    kind: Option<Kind>,
    next: State,
}

impl Matched {
    const fn token(length: usize, kind: Kind, next: State) -> Self {
        Self { length, text_start: 0, kind: Some(kind), next }
    }

    const fn skip(length: usize, next: State) -> Self {
        Self { length, text_start: 0, kind: None, next }
    }
}

const DIRECTIONS: [(&str, Direction); 2] = [("LR", Direction::LeftRight), ("TD", Direction::TopDown)];

/// Every token of `text`, ending with one `Finished`: every character is read by some rule.
///
/// As jison does, the rules are tried once more at the end of the text, where only those matching nothing can match.
pub(super) fn tokens(text: &str) -> Vec<Token> {
    let mut state = State::Initial;
    let mut position = 0;
    let mut tokens = Vec::new();
    let mut done = false;
    while !done {
        done = position == text.len();
        let matched = rule(state, &text[position..]);
        tokens.extend(matched.kind.map(|kind| Token { kind, start: position + matched.text_start, end: position + matched.length }));
        position += matched.length;
        state = matched.next;
    }
    tokens.push(Token { kind: Kind::Finished, start: text.len(), end: text.len() });
    tokens
}

pub(super) fn line_of(text: &str, at: usize) -> usize {
    text[..at].matches('\n').count() + 1
}

fn rule(state: State, rest: &str) -> Matched {
    let line = || until(rest, |char| char == '\n');
    match state {
        State::Initial => initial(rest),
        State::AccTitle => Matched::token(line(), Kind::AccTitleValue, State::Initial),
        State::AccDescr => Matched::token(line(), Kind::AccDescrValue, State::Initial),
        State::AccDescrMultiline if rest.starts_with('}') => Matched::skip(1, State::Initial),
        State::AccDescrMultiline => Matched::token(until(rest, |char| char == '}'), Kind::AccDescrMultilineValue, State::AccDescrMultiline),
    }
}

fn initial(rest: &str) -> Matched {
    let Some(first) = rest.chars().next() else {
        return Matched::token(0, Kind::Eof, State::Initial);
    };
    if first == '#' || starts_comment(first, rest) {
        return Matched::skip(first.len_utf8() + until(&rest[first.len_utf8()..], |char| char == '\n'), State::Initial);
    }
    if first == '\n' {
        return Matched::token(until(rest, |char| char != '\n'), Kind::Newline, State::Initial);
    }
    if is_space(first) {
        return Matched::skip(until(rest, |char| !is_space(char)), State::Initial);
    }
    header(rest)
        .or_else(|| text_after(rest, "title", Kind::Title))
        .or_else(|| keyword_then(rest, "accTitle", ':').map(|length| Matched::token(length, Kind::AccTitle, State::AccTitle)))
        .or_else(|| keyword_then(rest, "accDescr", ':').map(|length| Matched::token(length, Kind::AccDescr, State::AccDescr)))
        .or_else(|| keyword_then(rest, "accDescr", '{').map(|length| Matched::skip(length, State::AccDescrMultiline)))
        .or_else(|| text_after(rest, "section", Kind::Section))
        .or_else(|| text_after(rest, ":", Kind::Event))
        .or_else(|| period(rest))
        .unwrap_or(Matched::token(first.len_utf8(), Kind::Invalid, State::Initial))
}

/// `%(?!\{)[^\n]*` and `[^\}]%%[^\n]*`: a `%` not before a brace, or two after any character but a brace, a line end
/// included.
fn starts_comment(first: char, rest: &str) -> bool {
    let after_first = &rest[first.len_utf8()..];
    (first == '%' && !after_first.starts_with('{')) || (first != '}' && first.len_utf16() == 1 && after_first.starts_with("%%"))
}

/// `timeline[ \t]+LR\b`, `timeline[ \t]+TD\b`, then `timeline\b`, which is left to right.
fn header(rest: &str) -> Option<Matched> {
    let word = keyword(rest, "timeline")?;
    let blank = until(&rest[word..], |char| char != ' ' && char != '\t');
    let named = DIRECTIONS.iter().find_map(|&(name, direction)| {
        keyword(&rest[word + blank..], name).filter(|_| blank > 0).map(|length| (word + blank + length, direction))
    });
    let (length, direction) = named.unwrap_or((word, Direction::LeftRight));
    Some(Matched::token(length, Kind::Header(direction), State::Initial))
}

/// `word\s` then at least one character of a `kind` token's text, which leaves `word\s` out: `title\s[^\n]+`,
/// `section\s[^:\n]+` and `:\s(?:[^:\n]|:(?!\s))+`.
fn text_after(rest: &str, word: &str, kind: Kind) -> Option<Matched> {
    let after = rest.get(word.len()..).filter(|_| starts_with_ignoring_case(rest, word))?;
    let space = after.chars().next().filter(|&char| is_space(char))?;
    let text_start = word.len() + space.len_utf8();
    let length = text_length(&rest[text_start..], kind);
    (length > 0).then_some(Matched { length: text_start + length, text_start, kind: Some(kind), next: State::Initial })
}

/// `[^#:\n]+`.
fn period(rest: &str) -> Option<Matched> {
    let length = until(rest, |char| matches!(char, '#' | ':' | '\n'));
    (length > 0).then_some(Matched::token(length, Kind::Period, State::Initial))
}

/// How far the text of a title, a section or an event runs: an event's to a line end or a colon followed by a space,
/// so a colon with no space after it stays in its text.
fn text_length(text: &str, kind: Kind) -> usize {
    match kind {
        Kind::Section => until(text, |char| matches!(char, ':' | '\n')),
        Kind::Event => {
            let ends = |(at, char): &(usize, char)| *char == '\n' || (*char == ':' && text[at + 1..].starts_with(is_space));
            text.char_indices().find(ends).map_or(text.len(), |(at, _)| at)
        }
        _ => until(text, |char| char == '\n'),
    }
}

/// `word` and a word boundary, as jison adds one after a rule ending in a word character.
fn keyword(text: &str, word: &str) -> Option<usize> {
    let boundary = text.as_bytes().get(word.len()).is_none_or(|&byte| !byte.is_ascii_alphanumeric() && byte != b'_');
    (starts_with_ignoring_case(text, word) && boundary).then_some(word.len())
}

/// `word\s*"mark"\s*`.
fn keyword_then(text: &str, word: &str, mark: char) -> Option<usize> {
    let after = text.get(word.len()..).filter(|_| starts_with_ignoring_case(text, word))?;
    let space = until(after, |char| !is_space(char));
    let after_mark = after[space..].strip_prefix(mark)?;
    Some(text.len() - after_mark.len() + until(after_mark, |char| !is_space(char)))
}

fn starts_with_ignoring_case(text: &str, prefix: &str) -> bool {
    text.as_bytes().get(..prefix.len()).is_some_and(|start| start.eq_ignore_ascii_case(prefix.as_bytes()))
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
        tokens(text).into_iter().map(|token| (token.kind, &text[token.start..token.end])).collect()
    }

    #[test]
    fn the_header_ignores_case_names_a_direction_and_ends_at_a_word_boundary() {
        assert_eq!(texts("timeline\n")[0], (K::Header(Direction::LeftRight), "timeline"));
        assert_eq!(texts("Timeline \tlr\n")[0], (K::Header(Direction::LeftRight), "Timeline \tlr"));
        assert_eq!(texts("timeline TD\n")[0], (K::Header(Direction::TopDown), "timeline TD"));
        assert_eq!(texts("timeline TDx\n")[..2], [(K::Header(Direction::LeftRight), "timeline"), (K::Period, "TDx")]);
        assert_eq!(texts("timelines\n")[0], (K::Period, "timelines"));
    }

    #[test]
    fn a_period_runs_to_a_colon_a_hash_or_a_line_end_with_its_spaces() {
        assert_eq!(texts("  2002 : a\n")[0], (K::Period, "2002 "));
        assert_eq!(texts("2002 # gone\n")[..2], [(K::Period, "2002 "), (K::Newline, "\n")]);
    }

    #[test]
    fn an_event_keeps_a_colon_with_no_space_after_it_and_may_start_on_the_next_line() {
        assert_eq!(texts("2002 : a:b : c\n")[1..3], [(K::Event, "a:b "), (K::Event, "c")]);
        assert_eq!(texts("2002 :\n  next\n")[1], (K::Event, "  next"));
    }

    #[test]
    fn a_colon_with_no_space_after_it_is_invalid() {
        assert_eq!(texts("2002 :x\n")[1..3], [(K::Invalid, ":"), (K::Period, "x")]);
    }

    #[test]
    fn a_title_and_a_section_are_their_text_after_one_space() {
        assert_eq!(texts("TITLE  My  title \n")[0], (K::Title, " My  title "));
        assert_eq!(texts("section Stone Age : x\n")[..2], [(K::Section, "Stone Age "), (K::Event, "x")]);
        assert_eq!(texts("title\n  next\n")[0], (K::Title, "  next"));
        assert_eq!(texts("title\n")[0], (K::Period, "title"));
    }

    #[test]
    fn accessibility_values_run_to_the_line_end_or_the_closing_brace() {
        assert_eq!(texts("accTitle : a b\n")[..2], [(K::AccTitle, "accTitle : "), (K::AccTitleValue, "a b")]);
        assert_eq!(texts("accDescr: d\n")[..2], [(K::AccDescr, "accDescr: "), (K::AccDescrValue, "d")]);
        assert_eq!(texts("accDescr {\n  a\n}\n")[..2], [(K::AccDescrMultilineValue, "a\n"), (K::Newline, "\n")]);
    }

    #[test]
    fn a_percent_sign_not_before_a_brace_or_two_after_any_character_but_a_brace_start_a_comment() {
        assert_eq!(texts("%x\n")[0], (K::Newline, "\n"));
        assert_eq!(texts("%{x\n")[0], (K::Period, "%{x"));
        assert_eq!(texts("a%% gone\n")[0], (K::Newline, "\n"));
        assert_eq!(texts("}%% kept\n")[0], (K::Period, "}%% kept"));
        assert_eq!(texts("a %% kept\n")[0], (K::Period, "a %% kept"));
        assert_eq!(texts("a\n%%"), [(K::Period, "a"), (K::Eof, ""), (K::Finished, "")]);
    }

    #[test]
    fn the_end_of_the_text_is_eof_then_finished_but_inside_a_description_only_finished() {
        assert_eq!(texts("a"), [(K::Period, "a"), (K::Eof, ""), (K::Finished, "")]);
        assert_eq!(texts("accDescr { a"), [(K::AccDescrMultilineValue, "a"), (K::AccDescrMultilineValue, ""), (K::Finished, "")]);
    }
}
