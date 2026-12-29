//! Mermaid's requirement lexer (`requirementDiagram.jison`): its rules in its order, the first that matches wins, each
//! start condition a [`State`] on a stack.
//!
//! The rules are case-insensitive, and jison appends `\b` to a rule ending in a word character, so `test` is a way to
//! verify and `test_req` a name. A blank skips every line end after it, so one at the end of a line hides the line end
//! the grammar may need there.

use super::Invalid;
use crate::source::cursor::{self, TokenKind};
use crate::source::lexer::ignoring_case::{keyword, keyword_then, title};
use crate::source::lexer::{is_line_end, line_of, until};
use crate::source::{is_space, is_word};

/// A token kind, named after the grammar's.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Kind {
    /// `title` and its text, which no rule of the grammar takes.
    Title,
    AccTitle,
    AccTitleValue,
    AccDescr,
    AccDescrValue,
    AccDescrMultilineValue,
    Direction(Direction),
    Newline,
    RequirementDiagram,
    StructStart,
    StructStop,
    StyleSeparator,
    Colon,
    Id,
    Text,
    Risk,
    VerifyMethod,
    RequirementType(RequirementType),
    RiskLevel(RiskLevel),
    VerifyType(VerifyType),
    Element,
    RelationType(RelationType),
    Type,
    DocRef,
    Style,
    ClassDef,
    Class,
    ArrowLeft,
    ArrowRight,
    Line,
    /// Text without quotes, up to a character that ends it, the spaces at its end included.
    Unquoted,
    /// The text between two quotes.
    Quoted,
    Comma,
    /// A word of a styling statement.
    Alpha,
    /// `:`, `;`, `-` or `#` in a styling statement.
    StyleMark,
    /// `%` in a styling statement, which no rule of the grammar takes.
    Percent,
    /// The grammar's `EOF`, given once the lexer reaches the end of the text outside any other state.
    Eof,
    /// The end of the tokens, after which the parser reads nothing.
    End,
}

/// The way the diagram's ranks go.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(in crate::requirement) enum Direction {
    TB,
    BT,
    RL,
    LR,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(in crate::requirement) enum RequirementType {
    Requirement,
    Functional,
    Interface,
    Performance,
    Physical,
    DesignConstraint,
}

impl RequirementType {
    /// How mermaid writes it.
    pub(in crate::requirement) const fn name(self) -> &'static str {
        match self {
            Self::Requirement => "Requirement",
            Self::Functional => "Functional Requirement",
            Self::Interface => "Interface Requirement",
            Self::Performance => "Performance Requirement",
            Self::Physical => "Physical Requirement",
            Self::DesignConstraint => "Design Constraint",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(in crate::requirement) enum RiskLevel {
    Low,
    Medium,
    High,
}

impl RiskLevel {
    /// How mermaid writes it.
    pub(in crate::requirement) const fn name(self) -> &'static str {
        match self {
            Self::Low => "Low",
            Self::Medium => "Medium",
            Self::High => "High",
        }
    }
}

/// How a requirement is verified.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(in crate::requirement) enum VerifyType {
    Analysis,
    Demonstration,
    Inspection,
    Test,
}

impl VerifyType {
    /// How mermaid writes it.
    pub(in crate::requirement) const fn name(self) -> &'static str {
        match self {
            Self::Analysis => "Analysis",
            Self::Demonstration => "Demonstration",
            Self::Inspection => "Inspection",
            Self::Test => "Test",
        }
    }
}

/// How a requirement or an element relates to another.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(in crate::requirement) enum RelationType {
    Contains,
    Copies,
    Derives,
    Satisfies,
    Verifies,
    Refines,
    Traces,
}

impl RelationType {
    /// How mermaid writes it.
    pub(in crate::requirement) const fn name(self) -> &'static str {
        match self {
            Self::Contains => "contains",
            Self::Copies => "copies",
            Self::Derives => "derives",
            Self::Satisfies => "satisfies",
            Self::Verifies => "verifies",
            Self::Refines => "refines",
            Self::Traces => "traces",
        }
    }
}

impl TokenKind for Kind {
    const FINISHED: Self = Self::End;

    fn found(self, text: &str) -> String {
        match self {
            Self::End | Self::Eof => "end of text".to_owned(),
            _ => format!("{text:?}"),
        }
    }
}

pub(super) type Token = cursor::Token<Kind>;

/// A start condition of the lexer.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum State {
    Initial,
    Quotes,
    Style,
    AccTitle,
    AccDescr,
    AccDescrMultiline,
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
}

/// In the order the rules look for them: a line naming several goes by the first of these.
const DIRECTIONS: [(&str, Direction); 4] = [("tb", Direction::TB), ("bt", Direction::BT), ("rl", Direction::RL), ("lr", Direction::LR)];

/// Every word read as itself, each ending at a word boundary, so their order does not matter.
const KEYWORDS: [(&str, Kind); 31] = [
    ("requirementDiagram", Kind::RequirementDiagram),
    ("id", Kind::Id),
    ("text", Kind::Text),
    ("risk", Kind::Risk),
    ("verifyMethod", Kind::VerifyMethod),
    ("requirement", Kind::RequirementType(RequirementType::Requirement)),
    ("functionalRequirement", Kind::RequirementType(RequirementType::Functional)),
    ("interfaceRequirement", Kind::RequirementType(RequirementType::Interface)),
    ("performanceRequirement", Kind::RequirementType(RequirementType::Performance)),
    ("physicalRequirement", Kind::RequirementType(RequirementType::Physical)),
    ("designConstraint", Kind::RequirementType(RequirementType::DesignConstraint)),
    ("low", Kind::RiskLevel(RiskLevel::Low)),
    ("medium", Kind::RiskLevel(RiskLevel::Medium)),
    ("high", Kind::RiskLevel(RiskLevel::High)),
    ("analysis", Kind::VerifyType(VerifyType::Analysis)),
    ("demonstration", Kind::VerifyType(VerifyType::Demonstration)),
    ("inspection", Kind::VerifyType(VerifyType::Inspection)),
    ("test", Kind::VerifyType(VerifyType::Test)),
    ("element", Kind::Element),
    ("contains", Kind::RelationType(RelationType::Contains)),
    ("copies", Kind::RelationType(RelationType::Copies)),
    ("derives", Kind::RelationType(RelationType::Derives)),
    ("satisfies", Kind::RelationType(RelationType::Satisfies)),
    ("verifies", Kind::RelationType(RelationType::Verifies)),
    ("refines", Kind::RelationType(RelationType::Refines)),
    ("traces", Kind::RelationType(RelationType::Traces)),
    ("type", Kind::Type),
    ("docref", Kind::DocRef),
    ("style", Kind::Style),
    ("classDef", Kind::ClassDef),
    ("class", Kind::Class),
];

/// Every token of `text`, ending with one `End`; text no rule matches is an error.
///
/// As jison does, the rules are tried once more at the end of the text, where only those matching nothing can match.
pub(super) fn tokens(text: &str) -> Result<Vec<Token>, Invalid> {
    let mentions = direction_mentions(text);
    let mut states = vec![State::Initial];
    let mut position = 0;
    let mut tokens = Vec::new();
    let mut done = false;
    while !done {
        done = position == text.len();
        let state = *states.last().unwrap_or(&State::Initial);
        let matched = rule(state, &text[position..], direction(&mentions, text, position));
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
        }
    }
    tokens.push(Token { kind: Kind::End, start: text.len(), end: text.len() });
    Ok(tokens)
}

/// The first rule of `state` matching at the start of `rest`; `direction` is the token of a line naming one, if any.
fn rule(state: State, rest: &str, direction: Option<Matched>) -> Option<Matched> {
    match state {
        State::Initial => initial(rest, direction),
        State::Quotes => Some(quotes(rest)),
        State::Style => style(rest),
        State::AccTitle => Some(Matched::token(line_length(rest), Kind::AccTitleValue, Step::Pop)),
        State::AccDescr => Some(Matched::token(line_length(rest), Kind::AccDescrValue, Step::Pop)),
        State::AccDescrMultiline if rest.starts_with('}') => Some(Matched::skip(1, Step::Pop)),
        State::AccDescrMultiline => Some(Matched::token(until(rest, |char| char == '}'), Kind::AccDescrMultilineValue, Step::Stay)),
    }
}

fn initial(rest: &str, direction: Option<Matched>) -> Option<Matched> {
    if let Some(length) = title(rest, "title") {
        return Some(Matched::token(length, Kind::Title, Step::Stay));
    }
    if let Some(length) = keyword_then(rest, "accTitle", ':') {
        return Some(Matched::token(length, Kind::AccTitle, Step::Push(State::AccTitle)));
    }
    if let Some(length) = keyword_then(rest, "accDescr", ':') {
        return Some(Matched::token(length, Kind::AccDescr, Step::Push(State::AccDescr)));
    }
    if let Some(length) = keyword_then(rest, "accDescr", '{') {
        return Some(Matched::skip(length, Step::Push(State::AccDescrMultiline)));
    }
    direction.or_else(|| blank_or_comment(rest)).or_else(|| symbol(rest)).or_else(|| word(rest))
}

/// Line ends, then `\s+`, which skips the line ends after a blank too, then a comment: one `%` opens it, as jison reads
/// the grammar's `\%%`.
fn blank_or_comment(rest: &str) -> Option<Matched> {
    let first = rest.chars().next()?;
    match first {
        '\n' => Some(Matched::token(until(rest, |char| char != '\n'), Kind::Newline, Step::Stay)),
        '#' | '%' => Some(Matched::skip(line_length(rest), Step::Stay)),
        _ if is_space(first) => Some(Matched::skip(until(rest, |char| !is_space(char)), Step::Stay)),
        _ => None,
    }
}

/// The end of the text and the marks; `<` and `>` stand only in an arrow.
fn symbol(rest: &str) -> Option<Matched> {
    let token = |length, kind| Some(Matched::token(length, kind, Step::Stay));
    match rest.as_bytes() {
        [] => token(0, Kind::Eof),
        [b'{', ..] => token(1, Kind::StructStart),
        [b'}', ..] => token(1, Kind::StructStop),
        [b':', b':', b':', ..] => token(3, Kind::StyleSeparator),
        [b':', ..] => token(1, Kind::Colon),
        [b'<', b'-', ..] => token(2, Kind::ArrowLeft),
        [b'-', b'>', ..] => token(2, Kind::ArrowRight),
        [b'-', ..] => token(1, Kind::Line),
        [b',', ..] => token(1, Kind::Comma),
        [b'"', ..] => Some(Matched::skip(1, Step::Push(State::Quotes))),
        _ => None,
    }
}

/// A keyword, those opening a styling statement changing how the rest of their line is read, else text without quotes.
fn word(rest: &str) -> Option<Matched> {
    if let Some((length, kind)) = KEYWORDS.iter().find_map(|&(word, kind)| keyword(rest, word).map(|length| (length, kind))) {
        let step = if matches!(kind, Kind::Style | Kind::ClassDef | Kind::Class) { Step::Push(State::Style) } else { Step::Stay };
        return Some(Matched::token(length, kind, step));
    }
    let length = until(rest, |char| matches!(char, ':' | ',' | '\r' | '\n' | '{' | '<' | '>' | '-' | '='));
    rest.starts_with(is_word).then_some(Matched::token(length, Kind::Unquoted, Step::Stay))
}

fn quotes(rest: &str) -> Matched {
    if rest.starts_with('"') {
        Matched::skip(1, Step::Pop)
    } else {
        Matched::token(until(rest, |char| char == '"'), Kind::Quoted, Step::Stay)
    }
}

/// The rest of a styling statement's line: only a space is a blank there, and its line end gives no token.
fn style(rest: &str) -> Option<Matched> {
    let first = rest.chars().next()?;
    match first {
        ':' | ';' | '-' | '#' => Some(Matched::token(1, Kind::StyleMark, Step::Stay)),
        '%' => Some(Matched::token(1, Kind::Percent, Step::Stay)),
        ',' => Some(Matched::token(1, Kind::Comma, Step::Stay)),
        ' ' => Some(Matched::skip(1, Step::Stay)),
        '"' => Some(Matched::skip(1, Step::Push(State::Quotes))),
        '\n' => Some(Matched::skip(1, Step::Pop)),
        _ if is_word(first) => Some(Matched::token(until(rest, |char| !is_word(char)), Kind::Alpha, Step::Stay)),
        _ => None,
    }
}

/// Bytes up to the line's end.
fn line_length(rest: &str) -> usize {
    until(rest, |char| char == '\n')
}

/// A `direction\s+XX` of the text: where its line and it start, and where it ends.
#[derive(Debug, Clone, Copy)]
struct DirectionMention {
    line_start: usize,
    start: usize,
    end: usize,
    direction: Direction,
}

/// Every `direction\s+XX`, in order, found once so a long line is not read again for each of its tokens.
fn direction_mentions(text: &str) -> Vec<DirectionMention> {
    let lower = text.to_ascii_lowercase();
    let mut mentions = Vec::new();
    let mut line_start = 0;
    for line in lower.split_inclusive(is_line_end) {
        mentions.extend(line.match_indices("direction").filter_map(|(at, word)| {
            let start = line_start + at;
            let name = lower[start + word.len()..].strip_prefix(is_space)?.trim_start_matches(is_space);
            let &(code, direction) = DIRECTIONS.iter().find(|(code, _)| name.starts_with(code))?;
            Some(DirectionMention { line_start, start, end: lower.len() - name.len() + code.len(), direction })
        }));
        line_start += line.len();
    }
    mentions
}

/// `.*direction\s+XX[^\n]*`: a line naming a direction is one token from anywhere on it before that name, whatever else
/// it holds, up to the end of the line its last mention of that direction ends on.
fn direction(mentions: &[DirectionMention], text: &str, position: usize) -> Option<Matched> {
    let from = mentions.partition_point(|mention| mention.start < position);
    let to = mentions.partition_point(|mention| mention.line_start <= position);
    let on_line = mentions.get(from..to)?;
    let mention = DIRECTIONS.iter().find_map(|&(_, direction)| on_line.iter().rfind(|mention| mention.direction == direction))?;
    let length = mention.end - position + line_length(&text[mention.end..]);
    Some(Matched::token(length, Kind::Direction(mention.direction), Step::Stay))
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
    fn a_relationship_reads_its_ends_and_its_type() {
        assert_eq!(
            texts("test_req - Satisfies -> \"a b\""),
            [
                (K::Unquoted, "test_req "),
                (K::Line, "-"),
                (K::RelationType(RelationType::Satisfies), "Satisfies"),
                (K::ArrowRight, "->"),
                (K::Quoted, "a b"),
                (K::Eof, ""),
                (K::End, "")
            ]
        );
    }

    #[test]
    fn a_keyword_ends_at_a_word_boundary() {
        assert_eq!(kinds("test test_req")[..2], [K::VerifyType(VerifyType::Test), K::Unquoted]);
    }

    #[test]
    fn a_blank_before_a_line_end_hides_it() {
        assert_eq!(kinds("{\n}"), [K::StructStart, K::Newline, K::StructStop, K::Eof, K::End]);
        assert_eq!(kinds("{ \n\n}"), [K::StructStart, K::StructStop, K::Eof, K::End]);
    }

    #[test]
    fn a_direction_takes_its_whole_line_from_anywhere_before_it() {
        assert_eq!(texts("a - traces -> b direction LR c\n")[0], (K::Direction(Direction::LR), "a - traces -> b direction LR c"));
    }

    #[test]
    fn the_first_direction_in_the_rules_order_wins_and_its_last_mention_counts() {
        assert_eq!(texts("direction LR direction\nTB x\n")[0], (K::Direction(Direction::TB), "direction LR direction\nTB x"));
    }

    #[test]
    fn a_direction_on_a_later_line_leaves_the_lines_before_it() {
        assert_eq!(kinds("a\nxdirection BTy")[..3], [K::Unquoted, K::Newline, K::Direction(Direction::BT)]);
    }

    #[test]
    fn one_percent_or_a_hash_opens_a_comment() {
        assert_eq!(kinds("% a\n# b\n"), [K::Newline, K::Newline, K::Eof, K::End]);
    }

    #[test]
    fn a_styling_statement_ends_at_its_line_end_without_a_token() {
        assert_eq!(
            texts("classDef a fill:#f00,b\nc")[..9],
            [
                (K::ClassDef, "classDef"),
                (K::Alpha, "a"),
                (K::Alpha, "fill"),
                (K::StyleMark, ":"),
                (K::StyleMark, "#"),
                (K::Alpha, "f00"),
                (K::Comma, ","),
                (K::Alpha, "b"),
                (K::Unquoted, "c")
            ]
        );
    }

    #[test]
    fn a_title_is_a_token_only_with_a_text() {
        assert_eq!(texts("title a b#c")[0], (K::Title, "title a b"));
        assert_eq!(texts("title\n")[0], (K::Unquoted, "title"));
    }

    #[test]
    fn a_multiline_description_reads_up_to_its_brace() {
        assert_eq!(texts("accDescr {\n a\n b }")[0], (K::AccDescrMultilineValue, "a\n b "));
    }

    #[test]
    fn text_no_rule_reads_is_refused_with_its_line() {
        assert_eq!(tokens("a\n="), Err(Invalid::Unrecognized { line: 2 }));
        assert_eq!(tokens("style a fill:rgb(1)"), Err(Invalid::Unrecognized { line: 1 }));
    }
}
