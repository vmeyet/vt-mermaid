//! Mermaid's block lexer (`block.jison`): its rules in its order, the first that matches wins, each start condition a
//! [`State`] on a stack.
//!
//! Spaces and line ends are skipped alike, so statements need no separator.
//! A token the grammar has no place for anywhere (`accTitle`, `linkStyle`, a markdown string…) is refused where it is
//! read, as mermaid's parser refuses it once it gets there.

use super::Invalid;
use crate::source::{is_space, is_word};

/// A token kind, named after the grammar's.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Kind {
    /// `block-beta` or `block`: the header, or a block opening without a name.
    BlockDiagramKey,
    /// `block:`, a block opening with a name.
    IdBlock,
    /// `columns <n>`, or `columns auto` as none.
    Columns(Option<usize>),
    /// `space` or `space:<n>`, as many columns left empty.
    SpaceBlock(usize),
    ClassDef,
    ClassDefId,
    Class,
    Style,
    /// The ids a `class` or a `style` names, apart by commas.
    EntityIds,
    /// The rest of a `classDef`, `class` or `style` line.
    StyleData,
    End,
    NodeDStart,
    NodeDEnd,
    BlockArrowStart,
    BlockArrowEnd,
    Dir(Direction),
    NodeId,
    Str,
    Link,
    StartLink,
    LinkLabel,
    /// `:<n>`, the columns a block spans.
    Size(usize),
    /// The grammar's `EOF`, given once the lexer reaches the end of the text outside any shape or string.
    Eof,
    /// The end of the tokens, after which the parser reads nothing.
    Finished,
}

/// A way a block arrow points.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(in crate::block) enum Direction {
    Right,
    Left,
    X,
    Y,
    Up,
    Down,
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
    Node,
    BlockArrow,
    ArrowDir,
    String,
    MdString,
    LinkLabel,
    ClassDef,
    /// After `class` or `style`: `CLASS` and `STYLE_STMNT`.
    EntityIds,
    /// The rest of the line: `CLASSDEFID`, `CLASS_STYLE` and `STYLE_DEFINITION`.
    StyleData,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Step {
    Stay,
    Push(State),
    Pop,
    /// Leaves the state for another, as a `popState` then a `pushState` do.
    Swap(State),
    /// Leaves a block arrow's directions and the block arrow.
    PopTwice,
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
}

/// What a rule makes of the text at hand: a match, a token the grammar never takes, or nothing.
type Rule = Result<Option<Matched>, Refused>;

/// A token the grammar never takes, such as `accTitle`.
#[derive(Debug)]
struct Refused(usize);

/// The shapes' openings, in the rules' order.
const NODE_STARTS: [&str; 17] = ["-)", "(-", "))", ")", "(((", "((", "{{", "{", ">", "([", "(", "[[", "[|", "[(", "[\\", "[/", "["];
/// The shapes' closings, in the rules' order.
const NODE_ENDS: [&str; 17] = ["(((", ")))", "))", "}}", "}", "(-", "-)", "((", "]]", "(", "])", "\\]", "/]", ")]", ")", "]>", "]"];
const DIRECTIONS: [(&str, Direction); 6] = [
    ("right", Direction::Right),
    ("left", Direction::Left),
    ("x", Direction::X),
    ("y", Direction::Y),
    ("up", Direction::Up),
    ("down", Direction::Down),
];
/// Words mermaid's lexer reads into tokens its grammar never takes.
const REFUSED_WORDS: [&str; 3] = ["default", "linkStyle", "interpolate"];

/// Every token of `text`, ending with one `Finished`; text no rule matches, or a token the grammar never takes, is an
/// error.
///
/// As jison does, the rules are tried once more at the end of the text, where only those matching nothing can match.
pub(super) fn tokens(text: &str) -> Result<Vec<Token>, Invalid> {
    let mut states = vec![State::Initial];
    let mut position = 0;
    let mut tokens = Vec::new();
    let mut done = false;
    while !done {
        done = position == text.len();
        let state = *states.last().unwrap_or(&State::Initial);
        let rest = &text[position..];
        let matched = rule(state, rest).map_err(|Refused(length)| unexpected(text, position, length))?;
        let Some(matched) = matched else {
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
            Step::Swap(state) => {
                states.pop();
                states.push(state);
            }
            Step::PopTwice => states.truncate(states.len().saturating_sub(2)),
        }
    }
    tokens.push(Token { kind: Kind::Finished, start: text.len(), end: text.len() });
    Ok(tokens)
}

pub(super) fn line_of(text: &str, at: usize) -> usize {
    text[..at].matches('\n').count() + 1
}

fn unexpected(text: &str, at: usize, length: usize) -> Invalid {
    Invalid::Unexpected { line: line_of(text, at), found: format!("{:?}", &text[at..at + length]) }
}

fn rule(state: State, rest: &str) -> Rule {
    match state {
        State::Initial => initial(rest),
        State::Node => Ok(node(rest)),
        State::BlockArrow => Ok(string_start(rest).or_else(|| arrow_directions_start(rest))),
        State::ArrowDir => Ok(direction(rest)),
        State::String if rest.starts_with('"') => Ok(Some(Matched::skip(1, Step::Pop))),
        State::String => Ok(Some(Matched::token(until(rest, |char| char == '"'), Kind::Str, Step::Stay))),
        State::MdString => md_string(rest),
        State::LinkLabel => Ok(link_label(rest)),
        State::ClassDef => class_def(rest),
        State::EntityIds => Ok(entity_ids(rest).map(|length| Matched::token(length, Kind::EntityIds, Step::Swap(State::StyleData)))),
        State::StyleData => Ok(Some(Matched::token(until(rest, |char| char == '\n'), Kind::StyleData, Step::Pop))),
    }
}

fn initial(rest: &str) -> Rule {
    if let Some(length) = keyword(rest, "block-beta") {
        return Ok(Some(Matched::token(length, Kind::BlockDiagramKey, Step::Stay)));
    }
    if rest.starts_with("block:") {
        return Ok(Some(Matched::token(6, Kind::IdBlock, Step::Stay)));
    }
    if let Some(length) = keyword(rest, "block") {
        return Ok(Some(Matched::token(length, Kind::BlockDiagramKey, Step::Stay)));
    }
    let blank = spaces(rest);
    if blank > 0 {
        return Ok(Some(Matched::skip(blank, Step::Stay)));
    }
    if let Some(matched) = columns(rest).or_else(|| string_start(rest)).or_else(|| space_block(rest)) {
        return Ok(Some(matched));
    }
    if let Some(length) = REFUSED_WORDS.iter().find_map(|word| keyword(rest, word)) {
        return Err(Refused(length));
    }
    if let Some(matched) = statement_keyword(rest)? {
        return Ok(Some(matched));
    }
    if let Some(length) = keyword(rest, "end") {
        return Ok(Some(Matched::token(length + spaces(&rest[length..]), Kind::End, Step::Stay)));
    }
    if let Some(start) = NODE_STARTS.iter().find(|start| rest.starts_with(*start)) {
        return Ok(Some(Matched::token(start.len(), Kind::NodeDStart, Step::Push(State::Node))));
    }
    if rest.starts_with("<[") {
        return Ok(Some(Matched::token(2, Kind::BlockArrowStart, Step::Push(State::BlockArrow))));
    }
    let id = until(rest, |char| matches!(char, '(' | '[' | '-' | ')' | '{' | '}' | '<' | '>' | ':' | '=') || is_space(char));
    if id > 0 {
        return Ok(Some(Matched::token(id, Kind::NodeId, Step::Stay)));
    }
    if rest.is_empty() {
        return Ok(Some(Matched::token(0, Kind::Eof, Step::Stay)));
    }
    if let Some(matched) = link(rest).or_else(|| start_link(rest)) {
        return Ok(Some(matched));
    }
    Ok(rest
        .strip_prefix(':')
        .map(digits)
        .filter(|&length| length > 0)
        .map(|length| Matched::token(length + 1, Kind::Size(number(&rest[1..=length])), Step::Stay)))
}

/// `columns\s+auto\b` and `columns\s+[\d]+`.
fn columns(rest: &str) -> Option<Matched> {
    let after = rest.strip_prefix("columns")?;
    let blank = spaces(after);
    if blank == 0 {
        return None;
    }
    let value = &after[blank..];
    if let Some(length) = keyword(value, "auto") {
        return Some(Matched::token(7 + blank + length, Kind::Columns(None), Step::Stay));
    }
    let length = digits(value);
    (length > 0).then(|| Matched::token(7 + blank + length, Kind::Columns(Some(number(&value[..length]))), Step::Stay))
}

/// `space[:]\d+`, then `space\b` as one column.
fn space_block(rest: &str) -> Option<Matched> {
    let after = rest.strip_prefix("space")?;
    let length = after.strip_prefix(':').map_or(0, digits);
    if length > 0 {
        return Some(Matched::token(6 + length, Kind::SpaceBlock(number(&after[1..=length])), Step::Stay));
    }
    keyword(rest, "space").map(|length| Matched::token(length, Kind::SpaceBlock(1), Step::Stay))
}

/// `classDef\s+`, `class\s+`, `style\s+` and the accessibility statements, which the grammar never takes but for an
/// empty `accDescr { }`.
fn statement_keyword(rest: &str) -> Rule {
    let keywords =
        [("classDef", Kind::ClassDef, State::ClassDef), ("class", Kind::Class, State::EntityIds), ("style", Kind::Style, State::EntityIds)];
    for (word, kind, state) in keywords {
        let blank = rest.strip_prefix(word).map_or(0, spaces);
        if blank > 0 {
            return Ok(Some(Matched::token(word.len() + blank, kind, Step::Push(state))));
        }
    }
    let Some(after) = rest.strip_prefix("accTitle").or_else(|| rest.strip_prefix("accDescr")) else { return Ok(None) };
    let opening = &after[spaces(after)..];
    if opening.starts_with(':') {
        return Err(Refused(rest.len() - opening.len() + 1));
    }
    let Some(inside) = opening.strip_prefix('{').filter(|_| rest.starts_with("accDescr")) else { return Ok(None) };
    let content = &inside[spaces(inside)..];
    match content.strip_prefix('}') {
        Some(after_close) => Ok(Some(Matched::skip(rest.len() - after_close.len(), Step::Stay))),
        None => Err(Refused(rest.len() - content.len())),
    }
}

/// `"` opens a string, `"` then a backquote a markdown string.
fn string_start(rest: &str) -> Option<Matched> {
    if rest.starts_with("\"`") {
        return Some(Matched::skip(2, Step::Push(State::MdString)));
    }
    rest.starts_with('"').then_some(Matched::skip(1, Step::Push(State::String)))
}

fn node(rest: &str) -> Option<Matched> {
    if let Some(end) = NODE_ENDS.iter().find(|end| rest.starts_with(*end)) {
        return Some(Matched::token(end.len(), Kind::NodeDEnd, Step::Pop));
    }
    string_start(rest)
}

/// A markdown string's text, which mermaid hands its grammar as a token it never takes, and its end.
fn md_string(rest: &str) -> Rule {
    let length = until(rest, |char| matches!(char, '`' | '"'));
    if length > 0 {
        return Err(Refused(length));
    }
    Ok(rest.starts_with("`\"").then_some(Matched::skip(2, Step::Pop)))
}

/// `\]>\s*\(`: a block arrow's label ends and its directions start.
fn arrow_directions_start(rest: &str) -> Option<Matched> {
    let after = rest.strip_prefix("]>")?;
    let blank = spaces(after);
    after[blank..].starts_with('(').then_some(Matched::skip(3 + blank, Step::Push(State::ArrowDir)))
}

/// `,?\s*<direction>\s*`, then `\)\s*` closing the block arrow.
fn direction(rest: &str) -> Option<Matched> {
    let comma = usize::from(rest.starts_with(','));
    let before = comma + spaces(&rest[comma..]);
    for (word, direction) in DIRECTIONS {
        if rest[before..].starts_with(word) {
            let length = before + word.len() + spaces(&rest[before + word.len()..]);
            return Some(Matched::token(length, Kind::Dir(direction), Step::Stay));
        }
    }
    let after = rest.strip_prefix(')')?;
    Some(Matched::token(1 + spaces(after), Kind::BlockArrowEnd, Step::PopTwice))
}

/// After the start of a link with a label: the label's string, then the rest of the link.
fn link_label(rest: &str) -> Option<Matched> {
    if rest.starts_with("\"`") {
        return Some(Matched::skip(2, Step::Push(State::MdString)));
    }
    if rest.starts_with('"') {
        return Some(Matched::token(1, Kind::LinkLabel, Step::Push(State::String)));
    }
    link(rest).map(|matched| Matched { step: Step::Pop, ..matched })
}

/// `\s*[xo<]?--+[-xo>]\s*`, `\s*[xo<]?==+[=xo>]\s*` and `\s*[xo<]?-?\.+-[xo>]?\s*`; `~~~` never gets here, read as an
/// id first.
fn link(rest: &str) -> Option<Matched> {
    let (before, line) = link_body(rest);
    let body = repeated_line(line, '-').or_else(|| repeated_line(line, '=')).or_else(|| dotted_line(line))?;
    let length = before + body;
    Some(Matched::token(length + spaces(&rest[length..]), Kind::Link, Step::Stay))
}

/// `\s*[xo<]?--\s*`, `\s*[xo<]?==\s*` and `\s*[xo<]?-\.\s*`: a link going on with a label.
fn start_link(rest: &str) -> Option<Matched> {
    let (before, line) = link_body(rest);
    let start = ["--", "==", "-."].iter().find(|start| line.starts_with(*start))?;
    let length = before + start.len();
    Some(Matched::token(length + spaces(&rest[length..]), Kind::StartLink, Step::Push(State::LinkLabel)))
}

/// Bytes before a link's line, its spaces and its head at the start, and the line from there.
fn link_body(rest: &str) -> (usize, &str) {
    let blank = spaces(rest);
    let head = usize::from(rest[blank..].starts_with(['x', 'o', '<']));
    (blank + head, &rest[blank + head..])
}

/// `--+[-xo>]` or `==+[=xo>]`, for `mark` the `-` or the `=`.
fn repeated_line(line: &str, mark: char) -> Option<usize> {
    let run = until(line, |char| char != mark);
    if run >= 2 && line[run..].starts_with(['x', 'o', '>']) {
        return Some(run + 1);
    }
    (run >= 3).then_some(run)
}

/// `-?\.+-[xo>]?`.
fn dotted_line(line: &str) -> Option<usize> {
    let dash = usize::from(line.starts_with('-'));
    let dots = until(&line[dash..], |char| char != '.');
    let end = dash + dots;
    if dots == 0 || !line[end..].starts_with('-') {
        return None;
    }
    Some(end + 1 + usize::from(line[end + 1..].starts_with(['x', 'o', '>'])))
}

/// `DEFAULT\s+`, which the grammar never takes, then `\w+\s+`.
fn class_def(rest: &str) -> Rule {
    let word = until(rest, |char| !is_word(char));
    let blank = spaces(&rest[word..]);
    if word == 0 || blank == 0 {
        return Ok(None);
    }
    if &rest[..word] == "DEFAULT" {
        return Err(Refused(word + blank));
    }
    Ok(Some(Matched::token(word + blank, Kind::ClassDefId, Step::Swap(State::StyleData))))
}

/// `(\w+)+((,\s*\w+)*)`.
fn entity_ids(rest: &str) -> Option<usize> {
    let mut length = until(rest, |char| !is_word(char));
    if length == 0 {
        return None;
    }
    while let Some(after) = rest[length..].strip_prefix(',') {
        let blank = spaces(after);
        let word = until(&after[blank..], |char| !is_word(char));
        if word == 0 {
            break;
        }
        length += 1 + blank + word;
    }
    Some(length)
}

/// `word`, then a word boundary.
fn keyword(text: &str, word: &str) -> Option<usize> {
    let boundary = text.strip_prefix(word)?.chars().next().is_none_or(|char| !is_word(char));
    boundary.then_some(word.len())
}

fn spaces(text: &str) -> usize {
    until(text, |char| !is_space(char))
}

fn digits(text: &str) -> usize {
    until(text, |char| !char.is_ascii_digit())
}

/// The number ASCII `digits` write, as large as a `usize` holds.
fn number(digits: &str) -> usize {
    digits.parse().unwrap_or(usize::MAX)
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
    fn spaces_and_line_ends_are_skipped_alike() {
        assert_eq!(
            texts("block\n  a b\n"),
            [(K::BlockDiagramKey, "block"), (K::NodeId, "a"), (K::NodeId, "b"), (K::Eof, ""), (K::Finished, "")]
        );
    }

    #[test]
    fn a_shape_reads_its_opening_string_and_closing() {
        assert_eq!(texts("a((\"DB\"))")[..4], [(K::NodeId, "a"), (K::NodeDStart, "(("), (K::Str, "DB"), (K::NodeDEnd, "))")]);
    }

    #[test]
    fn a_block_arrow_reads_its_label_then_its_directions() {
        assert_eq!(
            texts("a<[\"go\"]>(x, down)")[1..6],
            [
                (K::BlockArrowStart, "<["),
                (K::Str, "go"),
                (K::Dir(Direction::X), "x"),
                (K::Dir(Direction::Down), ", down"),
                (K::BlockArrowEnd, ")")
            ]
        );
    }

    #[test]
    fn a_link_with_a_label_starts_then_ends_around_its_string() {
        assert_eq!(
            texts("A-- \"X\" -->B")[..6],
            [(K::NodeId, "A"), (K::StartLink, "-- "), (K::LinkLabel, "\""), (K::Str, "X"), (K::Link, " -->"), (K::NodeId, "B")]
        );
    }

    #[test]
    fn an_x_or_an_o_before_a_line_is_an_id_and_three_tildes_too() {
        assert_eq!(texts("b x--o a")[1..3], [(K::NodeId, "x"), (K::Link, "--o ")]);
        assert_eq!(texts("g~~~h")[0], (K::NodeId, "g~~~h"));
    }

    #[test]
    fn lines_read_as_mermaid_reads_them_and_a_start_wants_a_label() {
        assert_eq!(texts("a---b")[1], (K::Link, "---"));
        assert_eq!(texts("a<==>b")[1], (K::Link, "<==>"));
        assert_eq!(texts("a-.-b")[1], (K::Link, "-.-"));
        assert_eq!(texts("a-..->b")[1], (K::Link, "-..->"));
        assert_eq!(tokens("a--b"), Err(Invalid::Unrecognized { line: 1 }));
    }

    #[test]
    fn numbers_read_columns_spans_and_spaces_as_large_as_they_go() {
        assert_eq!(texts("columns 3")[0].0, K::Columns(Some(3)));
        assert_eq!(texts("columns auto")[0].0, K::Columns(None));
        assert_eq!(texts("space:2")[0].0, K::SpaceBlock(2));
        assert_eq!(texts("space")[0].0, K::SpaceBlock(1));
        assert_eq!(texts(&format!("a:{}", "9".repeat(40)))[1].0, K::Size(usize::MAX));
    }

    #[test]
    fn keywords_end_at_a_word_boundary() {
        assert_eq!(texts("blockArrow spaces columns endpoint")[..4].iter().map(|(kind, _)| *kind).collect::<Vec<_>>(), [K::NodeId; 4]);
    }

    #[test]
    fn a_style_line_reads_its_ids_and_the_rest_of_its_line() {
        assert_eq!(
            texts("style a,b fill:#f00\nc")[..4],
            [(K::Style, "style "), (K::EntityIds, "a,b"), (K::StyleData, " fill:#f00"), (K::NodeId, "c")]
        );
    }

    #[test]
    fn tokens_the_grammar_never_takes_are_refused() {
        for text in ["accTitle: a", "linkStyle 0", "a[\"`md`\"]", "accDescr { a }", "classDef DEFAULT fill:#f00"] {
            assert!(matches!(tokens(text), Err(Invalid::Unexpected { .. })), "{text}");
        }
        assert_eq!(texts("accDescr { }\na")[0], (K::NodeId, "a"));
    }

    #[test]
    fn text_no_rule_reads_is_unrecognized() {
        assert_eq!(tokens("block\n  a[ \"x\" ]"), Err(Invalid::Unrecognized { line: 2 }));
    }
}
