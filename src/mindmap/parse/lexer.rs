//! Mermaid's mindmap lexer (`mindmap.jison`): its rules in its order, the first that matches wins, each start condition a
//! [`State`] on a stack.
//!
//! Line ends and indents are tokens, as the grammar needs them. A mark counts only where a token starts, so `a:::b` and
//! `a %% b` are texts.

use super::Invalid;
use crate::source::cursor::{self, TokenKind};
use crate::source::is_space;
use crate::source::lexer::ignoring_case::keyword;
use crate::source::lexer::{is_line_end, line_of, starts_with_ignoring_case, until};

/// A token kind: the grammar's, a node being a topic here.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Kind {
    /// Blank lines, or a comment with the spaces and line ends before it.
    SpaceLine,
    Mindmap,
    /// One line end, with no blank line after it.
    Newline,
    /// Spaces not followed by a line end: the indent of what comes next.
    SpaceList,
    /// Text outside any outline, the spaces at its end included.
    TopicId,
    /// The mark opening a topic's outline.
    TopicStart,
    /// Text inside an outline, its quotes left out.
    TopicText,
    /// The mark closing a topic's outline, any of them whichever mark opened it.
    TopicEnd,
    Icon,
    Class,
    /// The grammar's `EOF`, given once the lexer reaches the end of the text outside any other state.
    Eof,
    /// The end of the tokens, after which the parser reads nothing.
    End,
}

impl TokenKind for Kind {
    const FINISHED: Self = Self::End;

    fn found(self, text: &str) -> String {
        match self {
            Self::End | Self::Eof => "end of text".to_owned(),
            Self::Newline | Self::SpaceLine => "line end".to_owned(),
            _ => format!("{text:?}"),
        }
    }
}

pub(super) type Token = cursor::Token<Kind>;

/// A start condition of the lexer.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum State {
    Initial,
    /// Inside a topic's outline.
    Topic,
    Quotes,
    /// Between `` "` `` and `` `" ``.
    MarkdownQuotes,
    Icon,
    Class,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Step {
    Stay,
    Push(State),
    Pop,
}

#[derive(Debug, Clone, Copy)]
struct Matched {
    length: usize,
    kind: Option<Kind>,
    step: Step,
}

impl Matched {
    const fn token(length: usize, kind: Kind, step: Step) -> Self {
        Self { length, kind: Some(kind), step }
    }

    const fn skip(length: usize, step: Step) -> Self {
        Self { length, kind: None, step }
    }

    /// A token of the text before the first character matching `stop`; none when that is no text.
    fn run(rest: &str, stop: impl Fn(char) -> bool, kind: Kind, step: Step) -> Option<Self> {
        Some(until(rest, stop)).filter(|&length| length > 0).map(|length| Self::token(length, kind, step))
    }
}

/// The marks opening an outline, in the order the rules try them.
const STARTS: [&str; 8] = ["-)", "(-", "))", ")", "((", "{{", "(", "["];
/// The marks closing an outline, in the order the rules try them.
const ENDS: [&str; 8] = ["))", ")", "]", "}}", "(-", "-)", "((", "("];

/// Every token of `text`, ending with one `End`; text no rule matches is an error.
///
/// As jison does, the rules are tried once more at the end of the text, where only those matching nothing can match.
pub(super) fn tokens(text: &str) -> Result<Vec<Token>, Invalid> {
    let mut states = vec![State::Initial];
    let mut position = 0;
    let mut tokens = Vec::new();
    let mut done = false;
    while !done {
        done = position == text.len();
        let Some(matched) = rule(*states.last().unwrap_or(&State::Initial), &text[position..]) else {
            if done {
                break;
            }
            return Err(Invalid::Unrecognized { line: line_of(text, position) });
        };
        tokens.extend(matched.kind.map(|kind| Token { kind, start: position, end: position + matched.length }));
        position += matched.length;
        match matched.step {
            Step::Stay => {}
            Step::Push(state) => states.push(state),
            Step::Pop => {
                states.pop();
            }
        }
    }
    tokens.push(Token { kind: Kind::End, start: text.len(), end: text.len() });
    Ok(tokens)
}

/// The first rule of `state` matching at the start of `rest`.
fn rule(state: State, rest: &str) -> Option<Matched> {
    match state {
        State::Initial => initial(rest),
        State::Topic => topic(rest),
        State::Quotes if rest.starts_with('"') => Some(Matched::skip(1, Step::Pop)),
        State::Quotes => Matched::run(rest, |char| char == '"', Kind::TopicText, Step::Stay),
        State::MarkdownQuotes if rest.starts_with("`\"") => Some(Matched::skip(2, Step::Pop)),
        State::MarkdownQuotes => Matched::run(rest, |char| matches!(char, '`' | '"'), Kind::TopicText, Step::Stay),
        State::Icon if rest.starts_with(')') => Some(Matched::skip(1, Step::Pop)),
        State::Icon => Matched::run(rest, |char| char == ')', Kind::Icon, Step::Stay),
        State::Class if rest.starts_with('\n') => Some(Matched::skip(1, Step::Pop)),
        State::Class => Matched::run(rest, is_line_end, Kind::Class, Step::Pop),
    }
}

fn initial(rest: &str) -> Option<Matched> {
    if let Some(length) = comment(rest) {
        return Some(Matched::token(length, Kind::SpaceLine, Step::Stay));
    }
    if let Some(length) = keyword(rest, "mindmap") {
        return Some(Matched::token(length, Kind::Mindmap, Step::Stay));
    }
    if rest.starts_with(":::") {
        return Some(Matched::skip(3, Step::Push(State::Class)));
    }
    if starts_with_ignoring_case(rest, "::icon(") {
        return Some(Matched::skip(7, Step::Push(State::Icon)));
    }
    if let Some(blank) = blank(rest) {
        return Some(blank);
    }
    if let Some(start) = STARTS.iter().find(|start| rest.starts_with(**start)) {
        return Some(Matched::token(start.len(), Kind::TopicStart, Step::Push(State::Topic)));
    }
    if rest.is_empty() {
        return Some(Matched::token(0, Kind::Eof, Step::Stay));
    }
    Matched::run(rest, |char| matches!(char, '(' | '[' | '\n' | ')' | '{' | '}'), Kind::TopicId, Step::Stay)
}

/// `\s*%%.*`.
fn comment(rest: &str) -> Option<usize> {
    let marker = until(rest, |char| !is_space(char));
    rest[marker..].starts_with("%%").then(|| marker + until(&rest[marker..], is_line_end))
}

/// Spaces: up to their last line end when anything comes before it, else a line end alone, else all of them.
fn blank(rest: &str) -> Option<Matched> {
    let spaces = until(rest, |char| !is_space(char));
    let (length, kind) = match rest[..spaces].rfind('\n') {
        Some(0) => (1, Kind::Newline),
        Some(last) => (last + 1, Kind::SpaceLine),
        None => (spaces, Kind::SpaceList),
    };
    (spaces > 0).then_some(Matched::token(length, kind, Step::Stay))
}

/// Inside an outline: a quote only where the text starts, and a `}` alone runs to the end of its line.
fn topic(rest: &str) -> Option<Matched> {
    if rest.starts_with("\"`") {
        return Some(Matched::skip(2, Step::Push(State::MarkdownQuotes)));
    }
    if rest.starts_with('"') {
        return Some(Matched::skip(1, Step::Push(State::Quotes)));
    }
    if let Some(end) = ENDS.iter().find(|end| rest.starts_with(**end)) {
        return Some(Matched::token(end.len(), Kind::TopicEnd, Step::Pop));
    }
    Matched::run(rest, |char| matches!(char, ')' | ']' | '(' | '}'), Kind::TopicText, Step::Stay)
        .or_else(|| Matched::run(rest, is_line_end, Kind::TopicText, Step::Stay))
}

#[cfg(test)]
mod tests {
    use super::*;

    use Kind as K;

    fn texts(text: &str) -> Vec<(Kind, &str)> {
        tokens(text).unwrap().into_iter().map(|token| (token.kind, &text[token.start..token.end])).collect()
    }

    fn kinds(text: &str) -> Vec<Kind> {
        tokens(text).unwrap().into_iter().map(|token| token.kind).collect()
    }

    #[test]
    fn a_topic_reads_its_indent_its_id_and_its_outline() {
        assert_eq!(
            texts("mindmap\n  a b((c d))\n"),
            [
                (K::Mindmap, "mindmap"),
                (K::Newline, "\n"),
                (K::SpaceList, "  "),
                (K::TopicId, "a b"),
                (K::TopicStart, "(("),
                (K::TopicText, "c d"),
                (K::TopicEnd, "))"),
                (K::Newline, "\n"),
                (K::Eof, ""),
                (K::End, "")
            ]
        );
    }

    #[test]
    fn blank_lines_are_one_token_up_to_the_last_line_end() {
        assert_eq!(texts("a\n \n\t\n  b")[..4], [(K::TopicId, "a"), (K::SpaceLine, "\n \n\t\n"), (K::SpaceList, "  "), (K::TopicId, "b")]);
    }

    #[test]
    fn a_comment_takes_the_blank_before_it_and_only_starts_a_token() {
        assert_eq!(texts("a\n  %% b\nc")[1], (K::SpaceLine, "\n  %% b"));
        assert_eq!(texts("a %% b")[0], (K::TopicId, "a %% b"));
    }

    #[test]
    fn a_keyword_in_any_case_is_read_wherever_a_token_starts() {
        assert_eq!(texts("MindMap x")[0], (K::Mindmap, "MindMap"));
        assert_eq!(texts("mindmaps")[0], (K::TopicId, "mindmaps"));
    }

    #[test]
    fn an_icon_and_a_class_are_read_only_where_a_token_starts() {
        assert_eq!(texts("::ICON(fa fa-x)\n")[..2], [(K::Icon, "fa fa-x"), (K::Newline, "\n")]);
        assert_eq!(texts(":::a b\n")[..2], [(K::Class, "a b"), (K::Newline, "\n")]);
        assert_eq!(texts("a:::b\n")[0], (K::TopicId, "a:::b"));
    }

    #[test]
    fn an_empty_class_takes_its_line_end_and_an_empty_icon_gives_no_token() {
        assert_eq!(kinds(":::\na"), [K::TopicId, K::Eof, K::End]);
        assert_eq!(kinds("::icon()\n"), [K::Newline, K::Eof, K::End]);
    }

    #[test]
    fn quotes_count_only_where_the_text_of_an_outline_starts() {
        assert_eq!(texts("[\"a ] b\"]")[1], (K::TopicText, "a ] b"));
        assert_eq!(texts("[\"`a\n**b**`\"]")[1], (K::TopicText, "a\n**b**"));
        assert_eq!(texts("[a \"b\"]")[1], (K::TopicText, "a \"b\""));
    }

    #[test]
    fn a_brace_alone_in_an_outline_takes_the_rest_of_its_line() {
        assert_eq!(texts("{{a}b}}\n")[1..4], [(K::TopicText, "a"), (K::TopicText, "}b}}"), (K::TopicText, "\n")]);
    }

    #[test]
    fn a_text_left_open_gives_no_eof() {
        assert_eq!(kinds("(a"), [K::TopicStart, K::TopicText, K::End]);
        assert_eq!(kinds("::icon(a"), [K::Icon, K::End]);
    }

    #[test]
    fn text_no_rule_reads_is_refused_with_its_line() {
        assert_eq!(tokens("a\n{b"), Err(Invalid::Unrecognized { line: 2 }));
        assert_eq!(tokens("[\"`a`b`\"]"), Err(Invalid::Unrecognized { line: 1 }));
    }
}
