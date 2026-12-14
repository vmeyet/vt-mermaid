//! Mermaid's gitGraph lexer, as Langium builds it from `gitGraph.langium`: its keywords longest first, then its
//! terminals in their order, the first that matches winning.
//!
//! A keyword not ending in `:` followed by more of a reference is that reference: `commits` is a branch name.
//! `gitGraph` is a keyword only before a space, a comment or the end of the text.
//! Spaces, comments, directives and YAML blocks are skipped; line ends are tokens, as statements end at one.

use super::Invalid;
use crate::source::cursor::{self, TokenKind};
use crate::source::lexer::langium::{self, LineKind, blanks, caption, comment, string};
use crate::source::lexer::{line_of, until};
use crate::source::{is_space, is_word};

/// A token kind, named after the grammar's.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Kind {
    /// `gitGraph`.
    Header,
    /// `gitGraph:`.
    HeaderColon,
    Colon,
    Direction(Direction),
    Commit,
    Branch,
    Merge,
    /// `checkout` or `switch`.
    Checkout,
    CherryPick,
    /// `id:`.
    Id,
    /// `msg:`.
    Message,
    /// `tag:`.
    Tag,
    /// `type:`.
    Type,
    /// `order:`.
    Order,
    /// `parent:`.
    Parent,
    CommitType(CommitType),
    /// A `title`, `accTitle` or `accDescr` statement.
    Caption,
    Int,
    Str,
    Newline,
    /// A branch name as written.
    Reference,
    /// The end of the tokens, after which the parser reads nothing.
    Finished,
}

/// The way a git graph's commits follow each other.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(in crate::git) enum Direction {
    LeftRight,
    TopBottom,
    BottomTop,
}

/// What a commit is, as mermaid draws it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(in crate::git) enum CommitType {
    Normal,
    Reverse,
    Highlight,
    Merge,
    CherryPick,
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

/// The keywords, longest first, as Langium orders them; `gitGraph` is matched apart.
const KEYWORDS: [(&str, Kind); 20] = [
    ("cherry-pick", Kind::CherryPick),
    ("gitGraph:", Kind::HeaderColon),
    ("HIGHLIGHT", Kind::CommitType(CommitType::Highlight)),
    ("checkout", Kind::Checkout),
    ("REVERSE", Kind::CommitType(CommitType::Reverse)),
    ("parent:", Kind::Parent),
    ("commit", Kind::Commit),
    ("NORMAL", Kind::CommitType(CommitType::Normal)),
    ("branch", Kind::Branch),
    ("order:", Kind::Order),
    ("switch", Kind::Checkout),
    ("type:", Kind::Type),
    ("merge", Kind::Merge),
    ("msg:", Kind::Message),
    ("tag:", Kind::Tag),
    ("id:", Kind::Id),
    ("LR", Kind::Direction(Direction::LeftRight)),
    ("TB", Kind::Direction(Direction::TopBottom)),
    ("BT", Kind::Direction(Direction::BottomTop)),
    (":", Kind::Colon),
];

/// Every token of `text`, ending with one `Finished`; text no token type matches is an error.
///
/// A directive is tried first, as no token type before it starts with `%%{`.
pub(super) fn tokens(text: &str) -> Result<Vec<Token>, Invalid> {
    let mut position = 0;
    let mut tokens = Vec::new();
    let mut directives = Directives::default();
    while position < text.len() {
        let rest = &text[position..];
        let (length, kind) = directives
            .at(rest)
            .map(|length| (length, None))
            .or_else(|| token(rest))
            .ok_or_else(|| Invalid::Unrecognized { line: line_of(text, position) })?;
        tokens.extend(kind.map(|kind| Token { kind, start: position, end: position + length }));
        position += length;
    }
    tokens.push(Token { kind: Kind::Finished, start: text.len(), end: text.len() });
    Ok(tokens)
}

/// The directives of one text, read in order: once a `%%{` finds no `}%%` closing it, none after it can, so the text
/// is searched in vain for a closer at most once.
#[derive(Debug, Default)]
struct Directives {
    unclosed: bool,
}

impl Directives {
    /// The bytes the directive at the start of `rest` takes, if one is there and may close.
    fn at(&mut self, rest: &str) -> Option<usize> {
        if self.unclosed {
            return None;
        }
        let length = directive(rest);
        self.unclosed = length.is_none() && rest.starts_with("%%{");
        length
    }
}

/// A terminal: the bytes it takes at the start of a text, if it matches there, and its kind; none when skipped.
type Terminal = (fn(&str) -> Option<usize>, Option<Kind>);

/// The terminals in Langium's order, after the keywords; `DIRECTIVE` is tried apart, in [`tokens`].
const TERMINALS: [Terminal; 8] = [
    (caption, Some(Kind::Caption)),
    (int, Some(Kind::Int)),
    (string, Some(Kind::Str)),
    (newline, Some(Kind::Newline)),
    (blanks, None),
    (yaml, None),
    (comment, None),
    (reference, Some(Kind::Reference)),
];

/// The bytes the first matching token type takes at the start of `rest`, and its kind; none for skipped text.
fn token(rest: &str) -> Option<(usize, Option<Kind>)> {
    if let Some(length) = header(rest) {
        return Some((length, Some(Kind::Header)));
    }
    if let Some(&(word, kind)) = KEYWORDS.iter().find(|(word, _)| rest.starts_with(word)) {
        let longer = reference(rest).filter(|&length| length > word.len() && !word.ends_with(':'));
        return Some(longer.map_or((word.len(), Some(kind)), |length| (length, Some(Kind::Reference))));
    }
    TERMINALS.iter().find_map(|&(matches, kind)| matches(rest).map(|length| (length, kind)))
}

/// `gitGraph(?:(?=%%)|(?!\S))`, tried in its place among the keywords: no keyword before it starts the same way.
fn header(rest: &str) -> Option<usize> {
    let after = rest.strip_prefix("gitGraph")?;
    (after.starts_with("%%") || after.chars().next().is_none_or(is_space)).then_some("gitGraph".len())
}

/// `REFERENCE`, `\w([-\./\w]*[-\w])?`.
fn reference(rest: &str) -> Option<usize> {
    let tail = rest.strip_prefix(is_word)?;
    let run = &tail[..until(tail, |char| !is_word(char) && !matches!(char, '-' | '.' | '/'))];
    Some(1 + run.trim_end_matches(['.', '/']).len())
}

/// `INT`, `0|[1-9][0-9]*(?!\.)`: the digits give one back rather than stand before a dot.
fn int(rest: &str) -> Option<usize> {
    if rest.starts_with('0') {
        return Some(1);
    }
    let digits = until(rest, |char| !char.is_ascii_digit());
    let before_dot = rest[digits..].starts_with('.');
    Some(digits.saturating_sub(usize::from(before_dot))).filter(|&length| length > 0)
}

fn newline(rest: &str) -> Option<usize> {
    rest.starts_with('\n').then_some(1)
}

/// `YAML`, `---[\t ]*\n(?:[\S\s]*?\n)?---(?:\n|(?!\S))`: up to the first closing fence, which starts a line.
fn yaml(rest: &str) -> Option<usize> {
    let body = rest.strip_prefix("---")?.trim_start_matches([' ', '\t']).strip_prefix('\n')?;
    let opened = rest.len() - body.len();
    std::iter::once(0)
        .chain(body.match_indices('\n').map(|(at, _)| at + 1))
        .find_map(|at| body[at..].strip_prefix("---").and_then(closed).map(|length| opened + at + 3 + length))
}

/// `DIRECTIVE`, `%%{[\S\s]*?}%%(?:\n|(?!\S))`, up to the first `}%%` that closes it.
fn directive(rest: &str) -> Option<usize> {
    let body = rest.strip_prefix("%%{")?;
    body.match_indices("}%%").find_map(|(at, _)| closed(&body[at + 3..]).map(|length| 3 + at + 3 + length))
}

/// `(?:\n|(?!\S))` at the start of `after`: the line end it takes, or none before a space or the end of the text.
fn closed(after: &str) -> Option<usize> {
    match after.chars().next() {
        Some('\n') => Some(1),
        Some(char) if !is_space(char) => None,
        _ => Some(0),
    }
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
    fn the_header_is_a_keyword_only_before_a_space_a_comment_or_the_end() {
        assert_eq!(texts("gitGraph TB:")[..3], [(K::Header, "gitGraph"), (K::Direction(Direction::TopBottom), "TB"), (K::Colon, ":")]);
        assert_eq!(texts("gitGraph:")[0], (K::HeaderColon, "gitGraph:"));
        assert_eq!(texts("gitGraph%% c")[..2], [(K::Header, "gitGraph"), (K::Finished, "")]);
        assert_eq!(texts("gitGraphs")[0], (K::Reference, "gitGraphs"));
    }

    #[test]
    fn a_keyword_followed_by_more_of_a_reference_is_that_reference_unless_it_ends_in_a_colon() {
        assert_eq!(
            texts("commits merge-x id:a LRx")[..5],
            [(K::Reference, "commits"), (K::Reference, "merge-x"), (K::Id, "id:"), (K::Reference, "a"), (K::Reference, "LRx")]
        );
    }

    #[test]
    fn a_reference_takes_dots_and_slashes_but_does_not_end_with_one() {
        assert_eq!(texts("feature/a.b- x")[0], (K::Reference, "feature/a.b-"));
        assert_eq!(tokens("a."), Err(Invalid::Unrecognized { line: 1 }));
    }

    #[test]
    fn an_int_gives_a_digit_back_rather_than_stand_before_a_dot() {
        assert_eq!(texts("12 05 12.5")[..5], [(K::Int, "12"), (K::Int, "0"), (K::Int, "5"), (K::Int, "1"), (K::Reference, "2.5")]);
    }

    #[test]
    fn a_title_caption_comes_before_any_reference() {
        assert_eq!(texts("titled")[..2], [(K::Caption, "title"), (K::Reference, "d")]);
        assert_eq!(texts("title  a b %% c\n")[..2], [(K::Caption, "title  a b "), (K::Newline, "\n")]);
    }

    #[test]
    fn spaces_comments_directives_and_yaml_blocks_are_skipped_with_the_line_end_after_them() {
        assert_eq!(texts("a %% c\n"), [(K::Reference, "a"), (K::Newline, "\n"), (K::Finished, "")]);
        assert_eq!(texts("a %%{x}%%\nb"), [(K::Reference, "a"), (K::Reference, "b"), (K::Finished, "")]);
        assert_eq!(texts("a ---\nx: 1\n---\nb"), [(K::Reference, "a"), (K::Reference, "b"), (K::Finished, "")]);
    }

    #[test]
    fn unclosed_directives_up_to_the_length_limit_are_read_as_comments() {
        let text = "%%{\n".repeat(MAX_SOURCE_BYTES / 4);

        assert_eq!(tokens(&text).map(|tokens| tokens.len()), Ok(MAX_SOURCE_BYTES / 4 + 1));
    }

    #[test]
    fn once_a_directive_is_unclosed_no_later_one_is_searched_for() {
        let mut directives = Directives::default();

        assert_eq!(directives.at("%%{x}%%"), Some(7));
        assert_eq!(directives.at("%%{ never closed"), None);
        assert_eq!(directives.at("%%{x}%%"), None);
    }

    #[test]
    fn text_no_token_type_reads_is_unrecognized() {
        for text in ["commit -1", "commit \"open", "a\u{a0}b", "#"] {
            assert_eq!(tokens(text), Err(Invalid::Unrecognized { line: 1 }), "{text:?}");
        }
    }
}
