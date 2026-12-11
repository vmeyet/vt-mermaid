//! Mermaid's gantt lexer (`gantt.jison`): its rules in its order, the first that matches wins, each start condition a
//! [`State`].
//!
//! The rules are case-insensitive, and jison appends `\b` to a rule ending in a word character, so `gantt` is the
//! header and `gantts` a task's name.
//! A setting, a title and a section are their text alone, after their keyword and one space, as the grammar's
//! `substr` leaves it; a task's data is its text after the `:`.

use crate::gantt::time::Weekend;
use crate::source::is_space;
use crate::source::lexer::ignoring_case::{keyword, keyword_then};
use crate::source::lexer::{strip_prefix_ignoring_case, until};

/// A token kind, named after the grammar's.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Kind {
    Newline,
    Gantt,
    /// A setting's keyword and its value, up to a `#`, a `;` or a line end; `todayMarker`'s takes a `#` in.
    Setting(Setting),
    InclusiveEndDates,
    TopAxis,
    Weekday(Weekday),
    Weekend(Weekend),
    Title,
    Section,
    AccTitle,
    AccTitleValue,
    AccDescr,
    AccDescrValue,
    AccDescrMultilineValue,
    /// A task's name: any text up to a `:` or a line end.
    TaskText,
    /// A task's data: the text after a `:`, up to a `#`, a `;` or a line end.
    TaskData,
    /// The task ids after `click`.
    Click,
    /// The link inside `href "…"`.
    Href,
    /// The function `call` names.
    CallbackName,
    /// The text inside `call`'s parentheses.
    CallbackArgs,
    /// A token the grammar never takes: `%%{`, a date opening a statement, `accDescription`, or a `:` no data follows.
    Invalid,
    /// The grammar's `EOF`, given once the lexer reaches the end of the text outside an exclusive start condition.
    Eof,
    /// The end of the tokens, after which the parser reads nothing.
    Finished,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Setting {
    DateFormat,
    AxisFormat,
    TickInterval,
    Includes,
    Excludes,
    TodayMarker,
}

/// The day a week starts on, as `weekday` sets it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub(in crate::gantt) enum Weekday {
    Monday,
    Tuesday,
    Wednesday,
    Thursday,
    Friday,
    Saturday,
    #[default]
    Sunday,
}

#[cfg(test)]
impl Weekday {
    /// Its place in the week, 0 for Sunday to 6 for Saturday, as [`Time::weekday`](crate::gantt::time::Time::weekday)
    /// counts.
    pub(in crate::gantt) const fn number(self) -> i64 {
        match self {
            Self::Sunday => 0,
            Self::Monday => 1,
            Self::Tuesday => 2,
            Self::Wednesday => 3,
            Self::Thursday => 4,
            Self::Friday => 5,
            Self::Saturday => 6,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct Token {
    pub(super) kind: Kind,
    pub(super) start: usize,
    pub(super) end: usize,
}

impl Token {
    /// The `Finished` token at the end of `text`.
    pub(super) fn finished(text: &str) -> Self {
        Self { kind: Kind::Finished, start: text.len(), end: text.len() }
    }
}

/// A start condition of the lexer.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum State {
    Initial,
    AccTitle,
    AccDescr,
    AccDescrMultiline,
    Href,
    CallbackName,
    CallbackArgs,
    Click,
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

/// A setting's keyword, and the characters its value stops before besides a line end.
type Valued = (&'static str, Setting, &'static [char]);

/// Tried before the keywords `inclusiveEndDates` and `topAxis`, the other settings after them.
const DATE_FORMAT: Valued = ("dateFormat", Setting::DateFormat, &['#', ';']);

const SETTINGS: [Valued; 5] = [
    ("axisFormat", Setting::AxisFormat, &['#', ';']),
    ("tickInterval", Setting::TickInterval, &['#', ';']),
    ("includes", Setting::Includes, &['#', ';']),
    ("excludes", Setting::Excludes, &['#', ';']),
    ("todayMarker", Setting::TodayMarker, &[';']),
];

const WEEKDAYS: [(&str, Weekday); 7] = [
    ("monday", Weekday::Monday),
    ("tuesday", Weekday::Tuesday),
    ("wednesday", Weekday::Wednesday),
    ("thursday", Weekday::Thursday),
    ("friday", Weekday::Friday),
    ("saturday", Weekday::Saturday),
    ("sunday", Weekday::Sunday),
];

const WEEKENDS: [(&str, Weekend); 2] = [("friday", Weekend::Friday), ("saturday", Weekend::Saturday)];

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
    tokens.push(Token::finished(text));
    tokens
}

fn rule(state: State, rest: &str) -> Matched {
    let up_to = |stop: char| until(rest, |char| char == stop);
    match state {
        State::Initial => initial(rest),
        State::AccTitle => Matched::token(up_to('\n'), Kind::AccTitleValue, State::Initial),
        State::AccDescr => Matched::token(up_to('\n'), Kind::AccDescrValue, State::Initial),
        State::AccDescrMultiline if rest.starts_with('}') => Matched::skip(1, State::Initial),
        State::AccDescrMultiline => Matched::token(up_to('}'), Kind::AccDescrMultilineValue, state),
        State::Href if rest.starts_with('"') => Matched::skip(1, State::Initial),
        State::Href => Matched::token(up_to('"'), Kind::Href, state),
        State::CallbackName => callback_name(rest),
        State::CallbackArgs if rest.starts_with(')') => Matched::skip(1, State::Initial),
        State::CallbackArgs => Matched::token(up_to(')'), Kind::CallbackArgs, state),
        State::Click => match rest.chars().next() {
            Some(first) if is_space(first) => Matched::skip(first.len_utf8(), State::Initial),
            _ => Matched::token(until(rest, is_space), Kind::Click, state),
        },
    }
}

fn initial(rest: &str) -> Matched {
    let Some(first) = rest.chars().next() else {
        return Matched::token(0, Kind::Eof, State::Initial);
    };
    if rest.starts_with("%%{") {
        return Matched::token(3, Kind::Invalid, State::Initial);
    }
    if let Some(matched) = accessibility(rest) {
        return matched;
    }
    if let Some(length) = comment(first, rest) {
        return Matched::skip(length, State::Initial);
    }
    if first == '\n' {
        return Matched::token(until(rest, |char| char != '\n'), Kind::Newline, State::Initial);
    }
    if is_space(first) {
        return Matched::skip(until(rest, |char| !is_space(char)), State::Initial);
    }
    interaction(rest).or_else(|| statement(rest)).unwrap_or_else(|| task(first, rest))
}

/// `accTitle\s*:\s*`, `accDescr\s*:\s*` and `accDescr\s*\{\s*`, each opening its start condition.
fn accessibility(rest: &str) -> Option<Matched> {
    keyword_then(rest, "accTitle", ':')
        .map(|length| Matched::token(length, Kind::AccTitle, State::AccTitle))
        .or_else(|| keyword_then(rest, "accDescr", ':').map(|length| Matched::token(length, Kind::AccDescr, State::AccDescr)))
        .or_else(|| keyword_then(rest, "accDescr", '{').map(|length| Matched::skip(length, State::AccDescrMultiline)))
}

/// The three comment rules: `%%[^\n]*`; any character but a brace then `%+[^\n]*`, a line end included; and
/// `%+[^\n]*\n*`, which takes the line ends after it too.
fn comment(first: char, rest: &str) -> Option<usize> {
    let after_first = &rest[first.len_utf8()..];
    let line = |text: &str| until(text, |char| char == '\n');
    if rest.starts_with("%%") {
        Some(line(rest))
    } else if first != '}' && first.len_utf16() == 1 && after_first.starts_with('%') {
        Some(first.len_utf8() + line(after_first))
    } else if first == '%' {
        let length = line(rest);
        Some(length + until(&rest[length..], |char| char != '\n'))
    } else {
        None
    }
}

/// `href[\s]+"`, `call[\s]+` and `click[\s]+`, each opening its start condition.
fn interaction(rest: &str) -> Option<Matched> {
    let spaced = |word: &str| {
        let after = strip_prefix_ignoring_case(rest, word)?;
        let spaces = until(after, |char| !is_space(char));
        (spaces > 0).then_some(word.len() + spaces)
    };
    if let Some(length) = spaced("href").filter(|&length| rest[length..].starts_with('"')) {
        return Some(Matched::skip(length + 1, State::Href));
    }
    spaced("call")
        .map(|length| Matched::skip(length, State::CallbackName))
        .or_else(|| spaced("click").map(|length| Matched::skip(length, State::Click)))
}

/// `\([\s]*\)` closes the call, `\(` opens its arguments, and `[^(]*` is the function's name.
fn callback_name(rest: &str) -> Matched {
    let Some(inside) = rest.strip_prefix('(') else {
        return Matched::token(until(rest, |char| char == '('), Kind::CallbackName, State::CallbackName);
    };
    let spaces = until(inside, |char| !is_space(char));
    match inside[spaces..].strip_prefix(')') {
        Some(_) => Matched::skip(1 + spaces + 1, State::Initial),
        None => Matched::skip(1, State::CallbackArgs),
    }
}

/// The keyword rules, from `gantt` to `section`, in the grammar's order.
fn statement(rest: &str) -> Option<Matched> {
    let word = |word: &str, kind: Kind| keyword(rest, word).map(|length| Matched::token(length, kind, State::Initial));
    let setting = |&(word, setting, stops): &Valued| valued(rest, word, stops, Kind::Setting(setting));
    word("gantt", Kind::Gantt)
        .or_else(|| setting(&DATE_FORMAT))
        .or_else(|| word("inclusiveEndDates", Kind::InclusiveEndDates))
        .or_else(|| word("topAxis", Kind::TopAxis))
        .or_else(|| SETTINGS.iter().find_map(setting))
        .or_else(|| WEEKDAYS.iter().find_map(|&(day, weekday)| day_after(rest, "weekday", day, Kind::Weekday(weekday))))
        .or_else(|| WEEKENDS.iter().find_map(|&(day, weekend)| day_after(rest, "weekend", day, Kind::Weekend(weekend))))
        .or_else(|| date(rest).map(|length| Matched::token(length, Kind::Invalid, State::Initial)))
        .or_else(|| valued(rest, "title", &[], Kind::Title))
        .or_else(|| valued(rest, "accDescription", &['#', ';'], Kind::Invalid))
        .or_else(|| valued(rest, "section", &[], Kind::Section))
}

/// `word\s` then at least one character up to a line end or one of `stops`, the token's text leaving `word\s` out.
fn valued(rest: &str, word: &str, stops: &[char], kind: Kind) -> Option<Matched> {
    let after = strip_prefix_ignoring_case(rest, word)?;
    let space = after.chars().next().filter(|&char| is_space(char))?;
    let text_start = word.len() + space.len_utf8();
    let length = until(&rest[text_start..], |char| char == '\n' || stops.contains(&char));
    (length > 0).then_some(Matched { length: text_start + length, text_start, kind: Some(kind), next: State::Initial })
}

/// `word\s+day\b`.
fn day_after(rest: &str, word: &str, day: &str, kind: Kind) -> Option<Matched> {
    let after = strip_prefix_ignoring_case(rest, word)?;
    let spaces = until(after, |char| !is_space(char));
    let length = keyword(&after[spaces..], day).filter(|_| spaces > 0)?;
    Some(Matched::token(word.len() + spaces + length, kind, State::Initial))
}

/// `\d\d\d\d-\d\d-\d\d\b`.
fn date(rest: &str) -> Option<usize> {
    let shaped = |(at, byte): (usize, &u8)| if at == 4 || at == 7 { *byte == b'-' } else { byte.is_ascii_digit() };
    if !rest.as_bytes().get(..10)?.iter().enumerate().all(shaped) {
        return None;
    }
    keyword(rest, &rest[..10])
}

/// `[^:\n]+` is a task's name, `:[^#\n;]+` its data, and a `:` alone is refused.
fn task(first: char, rest: &str) -> Matched {
    if first != ':' {
        return Matched::token(until(rest, |char| char == ':' || char == '\n'), Kind::TaskText, State::Initial);
    }
    match until(&rest[1..], |char| matches!(char, '#' | '\n' | ';')) {
        0 => Matched::token(1, Kind::Invalid, State::Initial),
        length => Matched { length: 1 + length, text_start: 1, kind: Some(Kind::TaskData), next: State::Initial },
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    use Kind as K;

    fn texts(text: &str) -> Vec<(Kind, &str)> {
        tokens(text).into_iter().map(|token| (token.kind, &text[token.start..token.end])).collect()
    }

    #[test]
    fn keywords_ignore_case_and_end_at_a_word_boundary() {
        assert_eq!(texts("GANTT\n")[0], (K::Gantt, "GANTT"));
        assert_eq!(texts("gantts\n")[0], (K::TaskText, "gantts"));
        assert_eq!(texts("InclusiveEndDates topaxis\n")[..2], [(K::InclusiveEndDates, "InclusiveEndDates"), (K::TopAxis, "topaxis")]);
    }

    #[test]
    fn a_setting_is_its_value_after_one_space_up_to_a_hash_a_semicolon_or_a_line_end() {
        assert_eq!(texts("dateFormat  YYYY-MM-DD # c\n")[0], (K::Setting(Setting::DateFormat), " YYYY-MM-DD "));
        assert_eq!(texts("excludes weekends;x\n")[0], (K::Setting(Setting::Excludes), "weekends"));
        assert_eq!(texts("todayMarker stroke:#f00;x\n")[0], (K::Setting(Setting::TodayMarker), "stroke:#f00"));
        assert_eq!(texts("dateFormat\nYYYY\n")[0], (K::Setting(Setting::DateFormat), "YYYY"));
    }

    #[test]
    fn a_setting_without_a_value_is_a_tasks_name() {
        assert_eq!(texts("axisFormat\n")[0], (K::TaskText, "axisFormat"));
    }

    #[test]
    fn weekday_and_weekend_name_a_day_after_spaces() {
        assert_eq!(texts("weekday  Monday\n")[0], (K::Weekday(Weekday::Monday), "weekday  Monday"));
        assert_eq!(texts("weekend friday\n")[0], (K::Weekend(Weekend::Friday), "weekend friday"));
        assert_eq!(texts("weekend sunday\n")[0], (K::TaskText, "weekend sunday"));
    }

    #[test]
    fn a_title_and_a_section_run_to_the_line_end_past_colons_and_hashes() {
        assert_eq!(texts("title A: #1; b\n")[0], (K::Title, "A: #1; b"));
        assert_eq!(texts("Section\tS : x\n")[0], (K::Section, "S : x"));
    }

    #[test]
    fn a_task_is_its_name_then_its_data_up_to_a_hash_a_semicolon_or_a_line_end() {
        assert_eq!(texts("A task :a1, 2014-01-01, 30d # c\n")[..2], [(K::TaskText, "A task "), (K::TaskData, "a1, 2014-01-01, 30d ")]);
        assert_eq!(texts("a :;\n")[1], (K::Invalid, ":"));
    }

    #[test]
    fn a_date_opening_a_statement_and_acc_description_are_refused() {
        assert_eq!(texts("2014-01-01 : 1d\n")[0], (K::Invalid, "2014-01-01"));
        assert_eq!(texts("2014-01-012 : 1d\n")[0], (K::TaskText, "2014-01-012 "));
        assert_eq!(texts("accDescription d\n")[0], (K::Invalid, "d"));
    }

    #[test]
    fn accessibility_values_run_to_the_line_end_or_the_closing_brace() {
        assert_eq!(texts("accTitle : a; b\n")[..2], [(K::AccTitle, "accTitle : "), (K::AccTitleValue, "a; b")]);
        assert_eq!(texts("accDescr: d\n")[..2], [(K::AccDescr, "accDescr: "), (K::AccDescrValue, "d")]);
        assert_eq!(texts("accDescr {\n  a\n}\n")[..2], [(K::AccDescrMultilineValue, "a\n"), (K::Newline, "\n")]);
    }

    #[test]
    fn click_reads_its_ids_then_href_and_call_in_any_order() {
        assert_eq!(
            texts("click a,b href \"https://x\" call f(1, \"x\")\n")[..4],
            [(K::Click, "a,b"), (K::Href, "https://x"), (K::CallbackName, "f"), (K::CallbackArgs, "1, \"x\"")]
        );
        assert_eq!(texts("call f( )\n")[..2], [(K::CallbackName, "f"), (K::Newline, "\n")]);
    }

    #[test]
    fn comments_start_at_two_percent_signs_one_after_any_character_but_a_brace_or_one_alone() {
        assert_eq!(texts("%% c\nx")[..2], [(K::Newline, "\n"), (K::TaskText, "x")]);
        assert_eq!(texts("a\n%c\nx")[..2], [(K::TaskText, "a"), (K::Newline, "\n")]);
        assert_eq!(texts("a%c\nx")[0], (K::Newline, "\n"));
        assert_eq!(texts("%c\n\nx")[0], (K::TaskText, "x"));
        assert_eq!(texts("}%c\n")[0], (K::TaskText, "}%c"));
        assert_eq!(texts("%%{x\n")[0], (K::Invalid, "%%{"));
    }

    #[test]
    fn spaces_before_a_line_end_take_it_in() {
        assert_eq!(texts("gantt  \n  b : 2d\n")[..2], [(K::Gantt, "gantt"), (K::TaskText, "b ")]);
    }

    #[test]
    fn the_end_of_the_text_is_eof_then_finished_but_inside_a_start_condition_only_finished() {
        assert_eq!(texts("a"), [(K::TaskText, "a"), (K::Eof, ""), (K::Finished, "")]);
        assert_eq!(texts("click a"), [(K::Click, "a"), (K::Click, ""), (K::Finished, "")]);
        assert_eq!(texts("accDescr { a"), [(K::AccDescrMultilineValue, "a"), (K::AccDescrMultilineValue, ""), (K::Finished, "")]);
    }
}
