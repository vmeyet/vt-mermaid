//! Mermaid's journey lexer (`journey.jison`): its rules in its order, the first that matches wins, each start condition a
//! [`State`].
//!
//! The rules are case-insensitive, and jison appends `\b` to a rule ending in a word character, so `journey` is the header
//! anywhere a token starts, and `journeys` a task.
//! A title, a section and a task's data are their text alone, as the grammar's `substr` leaves it.

use crate::source::cursor::{self, TokenKind};
use crate::source::is_space;
use crate::source::lexer::ignoring_case::{keyword, keyword_then};
use crate::source::lexer::{strip_prefix_ignoring_case, until};

/// A token kind, named after the grammar's.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Kind {
    Newline,
    Journey,
    Title,
    AccTitle,
    AccTitleValue,
    AccDescr,
    AccDescrValue,
    AccDescrMultilineValue,
    Section,
    /// Any text up to a `#`, a `:`, a `;` or a line end.
    TaskName,
    /// What follows a `:` up to a `#`, a `;` or a line end: a score, then actors after another `:`.
    TaskData,
    /// A `;`, or a `:` nothing follows, which the grammar never takes.
    Invalid,
    /// The grammar's `EOF`, given once the lexer reaches the end of the text outside an accessibility statement.
    Eof,
    /// The end of the tokens, after which the parser reads nothing.
    Finished,
}

impl TokenKind for Kind {
    const FINISHED: Self = Self::Finished;

    fn found(self, text: &str) -> String {
        match self {
            Self::Finished | Self::Eof => "end of text".to_owned(),
            Self::Newline => "line end".to_owned(),
            _ => format!("{text:?}"),
        }
    }
}

pub(super) type Token = cursor::Token<Kind>;

/// A start condition of the lexer.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum State {
    Initial,
    AccTitle,
    AccDescr,
    AccDescrMultiline,
}

/// A rule that matched: how far it goes, where its token's text starts in it, the token it gives if any, and the state it
/// leaves the lexer in.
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
    keyword(rest, "journey")
        .map(|length| Matched::token(length, Kind::Journey, State::Initial))
        .or_else(|| text_after(rest, "title", |char| matches!(char, '#' | '\n' | ';'), Kind::Title))
        .or_else(|| keyword_then(rest, "accTitle", ':').map(|length| Matched::token(length, Kind::AccTitle, State::AccTitle)))
        .or_else(|| keyword_then(rest, "accDescr", ':').map(|length| Matched::token(length, Kind::AccDescr, State::AccDescr)))
        .or_else(|| keyword_then(rest, "accDescr", '{').map(|length| Matched::skip(length, State::AccDescrMultiline)))
        .or_else(|| text_after(rest, "section", ends_name, Kind::Section))
        .or_else(|| task_name(rest))
        .or_else(|| task_data(rest))
        .unwrap_or(Matched::token(first.len_utf8(), Kind::Invalid, State::Initial))
}

/// `%(?!\{)[^\n]*` and `[^\}]%%[^\n]*`: a `%` not before a brace, or two after any character but a brace, a line end
/// included.
fn starts_comment(first: char, rest: &str) -> bool {
    let after_first = &rest[first.len_utf8()..];
    (first == '%' && !after_first.starts_with('{')) || (first != '}' && first.len_utf16() == 1 && after_first.starts_with("%%"))
}

/// `word\s` then at least one character up to `stop`, the token's text: `title\s[^#\n;]+` and `section\s[^#:\n;]+`.
fn text_after(rest: &str, word: &str, stop: impl Fn(char) -> bool, kind: Kind) -> Option<Matched> {
    let text = strip_prefix_ignoring_case(rest, word)?.strip_prefix(is_space)?;
    let text_start = rest.len() - text.len();
    let length = until(text, stop);
    (length > 0).then_some(Matched { length: text_start + length, text_start, kind: Some(kind), next: State::Initial })
}

/// `[^#:\n;]+`.
fn task_name(rest: &str) -> Option<Matched> {
    let length = until(rest, ends_name);
    (length > 0).then_some(Matched::token(length, Kind::TaskName, State::Initial))
}

/// `:[^#\n;]+`.
fn task_data(rest: &str) -> Option<Matched> {
    let length = until(rest.strip_prefix(':')?, |char| matches!(char, '#' | '\n' | ';'));
    (length > 0).then_some(Matched { length: 1 + length, text_start: 1, kind: Some(Kind::TaskData), next: State::Initial })
}

fn ends_name(char: char) -> bool {
    matches!(char, '#' | ':' | '\n' | ';')
}

#[cfg(test)]
mod tests {
    use super::*;

    use Kind as K;

    fn texts(text: &str) -> Vec<(Kind, &str)> {
        tokens(text).into_iter().map(|token| (token.kind, &text[token.start..token.end])).collect()
    }

    #[test]
    fn the_header_ignores_case_and_ends_at_a_word_boundary_wherever_a_token_starts() {
        assert_eq!(texts("Journey\n")[0], (K::Journey, "Journey"));
        assert_eq!(texts("journeys\n")[0], (K::TaskName, "journeys"));
        assert_eq!(texts("journey home: 5\n")[..3], [(K::Journey, "journey"), (K::TaskName, "home"), (K::TaskData, " 5")]);
    }

    #[test]
    fn a_task_is_a_name_with_its_spaces_then_all_that_follows_its_colon() {
        assert_eq!(texts("  Make tea : 5: Me, Cat \n")[..2], [(K::TaskName, "Make tea "), (K::TaskData, " 5: Me, Cat ")]);
        assert_eq!(texts("a:: Me\n")[..2], [(K::TaskName, "a"), (K::TaskData, ": Me")]);
    }

    #[test]
    fn a_hash_comments_the_rest_of_its_line_out() {
        assert_eq!(texts("a: 5 # b: 3\nc")[..4], [(K::TaskName, "a"), (K::TaskData, " 5 "), (K::Newline, "\n"), (K::TaskName, "c")]);
    }

    #[test]
    fn a_semicolon_and_a_colon_nothing_follows_are_invalid() {
        assert_eq!(texts("a: 5;\n")[2], (K::Invalid, ";"));
        assert_eq!(texts("a:\n")[1], (K::Invalid, ":"));
    }

    #[test]
    fn a_title_and_a_section_are_their_text_after_one_space() {
        assert_eq!(texts("TITLE  My: day \n")[0], (K::Title, " My: day "));
        assert_eq!(texts("section Go home: 5\n")[..2], [(K::Section, "Go home"), (K::TaskData, " 5")]);
        assert_eq!(texts("section\n  next\n")[0], (K::Section, "  next"));
        assert_eq!(texts("section  \n")[0], (K::Section, " "));
        assert_eq!(texts("section \n")[0], (K::TaskName, "section "));
    }

    #[test]
    fn accessibility_values_run_to_the_line_end_or_the_closing_brace() {
        assert_eq!(texts("accTitle : a b\n")[..2], [(K::AccTitle, "accTitle : "), (K::AccTitleValue, "a b")]);
        assert_eq!(texts("accDescr: d\n")[..2], [(K::AccDescr, "accDescr: "), (K::AccDescrValue, "d")]);
        assert_eq!(texts("accDescr {\n  a\n}\n")[..2], [(K::AccDescrMultilineValue, "a\n"), (K::Newline, "\n")]);
    }

    #[test]
    fn a_percent_sign_not_before_a_brace_or_two_after_any_character_but_a_brace_start_a_comment() {
        assert_eq!(texts("%gone\n")[0], (K::Newline, "\n"));
        assert_eq!(texts("%%{ gone\n")[0], (K::Newline, "\n"));
        assert_eq!(texts("a%% gone\n")[0], (K::Newline, "\n"));
        assert_eq!(texts("ab%% kept\n")[0], (K::TaskName, "ab%% kept"));
        assert_eq!(texts("%{ kept\n")[0], (K::TaskName, "%{ kept"));
        assert_eq!(texts("}%% kept\n")[0], (K::TaskName, "}%% kept"));
        assert_eq!(texts("\n%% gone\n\n")[0], (K::Newline, "\n\n"));
    }

    #[test]
    fn the_end_of_the_text_is_eof_then_finished_but_inside_a_description_only_finished() {
        assert_eq!(texts("a"), [(K::TaskName, "a"), (K::Eof, ""), (K::Finished, "")]);
        assert_eq!(texts("accDescr { a"), [(K::AccDescrMultilineValue, "a"), (K::AccDescrMultilineValue, ""), (K::Finished, "")]);
    }
}
