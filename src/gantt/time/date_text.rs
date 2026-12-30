//! A date as `new Date(text)` reads it in V8, the engine of Chrome and Node, under `TZ=UTC`: mermaid falls back to it for
//! a start `dateFormat` cannot read. An ISO date first, then V8's free form: `2019-09-1`, `Sep 1, 2019 2:30 PM`,
//! `9/1/2019 10:00 GMT+2`.
//!
//! V8 gives the free form what its ISO reading left unread, so both read one list of tokens, once from left to right.

use Token::{Number, Space, Symbol, Word};

use super::date::{Civil, Time};
use crate::source::is_space;
use crate::source::lexer::until;

/// Digits of a number that count, past its leading zeros; V8 drops those after them.
const SIGNIFICANT_DIGITS: usize = 9;
const MONTHS: [&str; 12] = ["jan", "feb", "mar", "apr", "may", "jun", "jul", "aug", "sep", "oct", "nov", "dec"];

impl Time {
    /// The moment `text` names as `new Date(text)` reads it; none outside the years -10000 to 10000, which mermaid
    /// refuses too.
    pub(crate) fn from_text(text: &str) -> Option<Self> {
        let tokens = tokens(text);
        match iso(&tokens) {
            Iso::Date(date) => date.time(),
            Iso::Unfinished { numbers, rest } => FreeForm::read(numbers, rest)?.date()?.time(),
            Iso::Refused => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Token {
    Number {
        value: i64,
        digits: usize,
    },
    /// `:`, `-`, `+`, `.` or `)`.
    Symbol(char),
    Word(Named),
    Space,
    /// Text in parentheses, or a character with no meaning.
    Other,
}

/// What a word names: a month by its first three letters, anything else by the whole word.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Named {
    Month(i64),
    /// `am` or `pm`, by the hours it adds.
    HalfDay(i64),
    /// `Z`.
    Zulu,
    /// Another time zone, by its hours from UTC.
    Zone(i64),
    /// The `T` before an ISO time.
    Clock,
    Nothing,
}

fn tokens(text: &str) -> Vec<Token> {
    let mut tokens = Vec::new();
    let mut rest = text;
    while let Some(first) = rest.chars().next() {
        let (token, length) = match first {
            '0'..='9' => number(&rest[..until(rest, |c| !c.is_ascii_digit())]),
            ':' | '-' | '+' | '.' | ')' => (Symbol(first), 1),
            '(' => (Token::Other, parentheses(rest)),
            space if is_space(space) => (Space, space.len_utf8()),
            letter if letter >= 'A' => word(&rest[..until(rest, |c| c < 'A' || is_space(c))]),
            other => (Token::Other, other.len_utf8()),
        };
        tokens.push(token);
        rest = &rest[length..];
    }
    tokens
}

fn number(digits: &str) -> (Token, usize) {
    let significant = digits.trim_start_matches('0').bytes().take(SIGNIFICANT_DIGITS);
    let value = significant.fold(0, |value, digit| value * 10 + i64::from(digit - b'0'));
    (Number { value, digits: digits.len() }, digits.len())
}

fn word(word: &str) -> (Token, usize) {
    let lowercase = word.to_ascii_lowercase();
    let named = match lowercase.as_str() {
        "am" => Named::HalfDay(0),
        "pm" => Named::HalfDay(12),
        "z" => Named::Zulu,
        "ut" | "utc" | "gmt" => Named::Zone(0),
        "edt" => Named::Zone(-4),
        "est" | "cdt" => Named::Zone(-5),
        "cst" | "mdt" => Named::Zone(-6),
        "mst" | "pdt" => Named::Zone(-7),
        "pst" => Named::Zone(-8),
        "t" => Named::Clock,
        other => (1..).zip(MONTHS).find(|(_, month)| other.starts_with(month)).map_or(Named::Nothing, |(month, _)| Named::Month(month)),
    };
    (Word(named), word.len())
}

/// Bytes to the `)` closing the `(` that `text` opens with, or to the end of the text.
fn parentheses(text: &str) -> usize {
    let mut open = 0_usize;
    let close = text.char_indices().find(|&(_, c)| {
        match c {
            '(' => open += 1,
            ')' => open -= 1,
            _ => {}
        }
        open == 0
    });
    close.map_or(text.len(), |(at, _)| at + 1)
}

/// The fields a text names, each in its range.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Date {
    year: i64,
    month: i64,
    day: i64,
    /// Hours, minutes, seconds and milliseconds.
    clock: [i64; 4],
    /// Minutes its clock is ahead of UTC.
    offset: i64,
}

impl Date {
    fn time(self) -> Option<Time> {
        let Self { year, month, day, clock: [hour, minute, second, milli], offset } = self;
        Time::from_civil(Civil { year, month, day, hour, minute: minute - offset, second, milli })
    }
}

/// What reading a text as an ISO date gives.
#[derive(Debug, Clone, PartialEq, Eq)]
enum Iso<'t> {
    Date(Date),
    /// It stops being one after the `numbers` read, `rest` left to the free form.
    Unfinished {
        numbers: Vec<i64>,
        rest: &'t [Token],
    },
    /// An ISO date before a time that is not ISO, which the free form does not read either.
    Refused,
}

/// `[±YY]YYYY[-MM[-DD]]`, then `THH:mm[:ss[.fraction]]` and an offset from UTC.
fn iso(tokens: &[Token]) -> Iso<'_> {
    let (year, rest) = match tokens {
        [Symbol('+'), Number { value, digits: 6 }, rest @ ..] | [Number { value, digits: 4 }, rest @ ..] => (*value, rest),
        [Symbol('-'), Number { value: 0, digits: 6 }, rest @ ..] => return Iso::Unfinished { numbers: Vec::new(), rest },
        [Symbol('-'), Number { value, digits: 6 }, rest @ ..] => (-value, rest),
        rest => return Iso::Unfinished { numbers: Vec::new(), rest },
    };
    let mut numbers = vec![year];
    let mut rest = rest;
    for last in [12, 31] {
        rest = match rest {
            [Symbol('-'), Number { value, digits: 2 }, after @ ..] if (1..=last).contains(value) => {
                numbers.push(*value);
                after
            }
            [Symbol('-'), rest @ ..] => return Iso::Unfinished { numbers, rest },
            _ => break,
        };
    }
    let (clock, offset) = match rest {
        [] => ([0; 4], 0),
        [Word(Named::Clock), clock @ ..] => match iso_clock(clock) {
            Some(clock) => clock,
            None => return Iso::Refused,
        },
        _ => return Iso::Unfinished { numbers, rest },
    };
    let field = |at: usize| numbers.get(at).copied().unwrap_or(1);
    Iso::Date(Date { year, month: field(1), day: field(2), clock, offset })
}

/// `HH:mm[:ss[.fraction]]` up to 24:00, and the minutes it is ahead of UTC, as `Z`, `±HH:mm` or `±HHmm` says.
fn iso_clock(tokens: &[Token]) -> Option<([i64; 4], i64)> {
    let [Number { value: hour, digits: 2 }, Symbol(':'), Number { value: minute, digits: 2 }, rest @ ..] = tokens else {
        return None;
    };
    let (second, milli, rest) = match rest {
        [Symbol(':'), Number { value, digits: 2 }, Symbol('.'), Number { value: fraction, digits }, rest @ ..] => {
            (*value, millis(*fraction, *digits), rest)
        }
        [Symbol(':'), Number { value, digits: 2 }, rest @ ..] => (*value, 0, rest),
        rest => (0, 0, rest),
    };
    let offset = match rest {
        [] | [Word(Named::Zulu)] => 0,
        [Symbol(sign @ ('+' | '-')), Number { value, digits: 4 }] => iso_offset(*sign, value / 100, value % 100)?,
        [Symbol(sign @ ('+' | '-')), Number { value: hours, digits: 2 }, Symbol(':'), Number { value: minutes, digits: 2 }] => {
            iso_offset(*sign, *hours, *minutes)?
        }
        _ => return None,
    };
    valid_clock([*hour, *minute, second, milli]).map(|clock| (clock, offset))
}

fn iso_offset(sign: char, hours: i64, minutes: i64) -> Option<i64> {
    (hours < 24 && minutes < 60).then(|| signed(sign, hours * 60 + minutes))
}

fn signed(sign: char, value: i64) -> i64 {
    if sign == '-' { -value } else { value }
}

/// `clock` when each field is in its range: at most 23:59:59.999, or 24:00.
fn valid_clock(clock: [i64; 4]) -> Option<[i64; 4]> {
    let [hour, minute, second, milli] = clock;
    ((hour < 24 && minute < 60 && second < 60 && milli < 1000) || clock == [24, 0, 0, 0]).then_some(clock)
}

/// The milliseconds a fraction of a second written with `digits` digits holds, cut to whole ones.
fn millis(fraction: i64, digits: usize) -> i64 {
    match digits {
        1 => fraction * 100,
        2 => fraction * 10,
        _ => (3..digits.min(SIGNIFICANT_DIGITS)).fold(fraction, |millis, _| millis / 10),
    }
}

/// What V8's free form has read so far.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
struct FreeForm {
    /// The numbers of the date, at most 3, in the order written.
    numbers: Vec<i64>,
    /// The month a word names.
    month: Option<i64>,
    /// The numbers of the time, at most 4.
    clock: Vec<i64>,
    /// The hours `am` or `pm` adds.
    half_day: Option<i64>,
    offset: Option<Offset>,
}

/// How far the clock is ahead of UTC: its minutes are none while they may still come, as in `GMT+02:30`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Offset {
    sign: char,
    hours: i64,
    minutes: Option<i64>,
}

impl FreeForm {
    /// Reads `tokens` after the `numbers` already read; none for text V8 refuses.
    fn read(numbers: Vec<i64>, tokens: &[Token]) -> Option<Self> {
        let mut read = Self { numbers, ..Self::default() };
        let mut any_number = !read.numbers.is_empty();
        let mut rest = tokens;
        while let [token, after @ ..] = rest {
            rest = match *token {
                Number { value, .. } => {
                    any_number = true;
                    read.number(value, after)?
                }
                Word(named) => read.word(named, any_number, after)?,
                Symbol(sign @ ('+' | '-')) if read.takes_offset() => {
                    any_number = true;
                    read.offset(sign, after)?
                }
                Symbol('+' | '-' | ')') if any_number => return None,
                _ => after,
            };
        }
        Some(read)
    }

    /// Takes the number `value` with the symbols after it that belong to it, and gives what follows.
    fn number<'t>(&mut self, value: i64, after: &'t [Token]) -> Option<&'t [Token]> {
        match after {
            [Symbol(':'), Symbol(':'), rest @ ..] => {
                self.clock.is_empty().then(|| self.clock.extend([value, 0]))?;
                return Some(rest);
            }
            [Symbol(':'), Symbol('.'), rest @ ..] | [Symbol(':'), rest @ ..] => {
                (self.clock.len() < 4).then(|| self.clock.push(value))?;
                return Some(rest);
            }
            [Symbol('.'), rest @ ..] if self.continues_clock(value) => {
                let [Number { value: fraction, digits }, rest @ ..] = rest else { return None };
                self.clock.push(value);
                self.end_clock(millis(*fraction, *digits));
                return Some(rest);
            }
            _ => {}
        }
        let after = after.strip_prefix(&[Symbol('.')]).unwrap_or(after);
        if let Some(offset) = self.offset.as_mut().filter(|offset| offset.minutes.is_none() && value < 60) {
            offset.minutes = Some(value);
            return Some(after);
        }
        if self.continues_clock(value) {
            self.end_clock(value);
            return matches!(after, [] | [Space | Word(Named::Zulu) | Symbol('+' | '-'), ..]).then_some(after);
        }
        (self.numbers.len() < 3).then(|| self.numbers.push(value))?;
        Some(without_dash(after))
    }

    /// Takes a word, `any_number` telling whether a number came before it, and gives what follows.
    fn word<'t>(&mut self, named: Named, any_number: bool, after: &'t [Token]) -> Option<&'t [Token]> {
        match named {
            Named::HalfDay(hours) if !self.clock.is_empty() => self.half_day = Some(hours),
            Named::Month(month) => {
                self.month = Some(month);
                return Some(without_dash(after));
            }
            Named::Zulu if any_number => self.offset = Some(Offset { sign: '+', hours: 0, minutes: Some(0) }),
            Named::Zone(hours) if any_number => {
                let sign = if hours < 0 { '-' } else { '+' };
                self.offset = Some(Offset { sign, hours: hours.abs(), minutes: Some(0) });
            }
            _ if any_number || matches!(after, [Number { .. }, ..]) => return None,
            _ => {}
        }
        Some(after)
    }

    /// Whether a sign opens an offset from UTC: after a time, or after a time zone that is UTC.
    fn takes_offset(&self) -> bool {
        !self.clock.is_empty() || matches!(self.offset, Some(Offset { hours: 0, minutes: Some(0), .. }))
    }

    /// Takes the offset after its `sign`: `±H`, `±HH`, `±HHmm` or `±HH:mm`, and gives what follows.
    fn offset<'t>(&mut self, sign: char, after: &'t [Token]) -> Option<&'t [Token]> {
        let (value, digits, after) = match after {
            [Number { value, digits }, rest @ ..] => (*value, *digits, rest),
            _ => (0, 0, after),
        };
        let (hours, minutes) = match (digits, after) {
            (_, [Symbol(':'), ..]) => (value, None),
            (1 | 2, _) => (value, Some(0)),
            (3 | 4, _) => (value / 100, Some(value % 100)),
            _ => return None,
        };
        self.offset = Some(Offset { sign, hours, minutes });
        Some(after)
    }

    /// Whether `value` is the next field of a time already begun.
    fn continues_clock(&self, value: i64) -> bool {
        match self.clock.len() {
            1 | 2 => value < 60,
            3 => value < 1000,
            _ => false,
        }
    }

    /// Takes the last field written of the time, left out once it has all 4, and makes those after it 0.
    fn end_clock(&mut self, value: i64) {
        self.clock.push(value);
        self.clock.resize(4, 0);
    }

    /// The date read, its numbers left out 1: year, month and day when the first is no day of a month, else month, day
    /// and year; a year under 50 is in the 2000s, one under 100 in the 1900s.
    fn date(self) -> Option<Date> {
        let is_day = |number: i64| (1..=31).contains(&number);
        let first = *self.numbers.first()?;
        let number = |at: usize| self.numbers.get(at).copied().unwrap_or(1);
        let (year, month, day) = match self.month {
            Some(month) if is_day(first) => (number(1), month, first),
            Some(month) => (first, month, number(1)),
            None if is_day(first) => (number(2), first, number(1)),
            None => (first, number(1), number(2)),
        };
        let year = match year {
            0..=49 => year + 2000,
            50..=99 => year + 1900,
            _ => year,
        };
        let offset = self.offset.map_or(0, |offset| signed(offset.sign, offset.hours * 60 + offset.minutes.unwrap_or(0)));
        let valid = (1..=12).contains(&month) && is_day(day);
        valid.then_some(Date { year, month, day, clock: clock(&self.clock, self.half_day)?, offset })
    }
}

/// The time `fields` name, those left out 0, `half_day` added to its hour on a 12-hour clock.
fn clock(fields: &[i64], half_day: Option<i64>) -> Option<[i64; 4]> {
    let field = |at: usize| fields.get(at).copied().unwrap_or(0);
    let hour = match half_day {
        Some(_) if field(0) > 12 => return None,
        Some(hours) => field(0) % 12 + hours,
        None => field(0),
    };
    valid_clock([hour, field(1), field(2), field(3)])
}

fn without_dash(tokens: &[Token]) -> &[Token] {
    tokens.strip_prefix(&[Symbol('-')]).unwrap_or(tokens)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// `text` read, written back as ISO.
    fn iso(text: &str) -> Option<String> {
        let Civil { year, month, day, hour, minute, second, milli } = Time::from_text(text)?.civil();
        Some(format!("{year:04}-{month:02}-{day:02} {hour:02}:{minute:02}:{second:02}.{milli:03}"))
    }

    fn assert_read(dates: &[(&str, &str)]) {
        for (text, date) in dates {
            assert_eq!(iso(text).as_deref(), Some(*date), "{text}");
        }
    }

    #[test]
    fn an_iso_date_reads_with_its_time_and_its_offset_from_utc() {
        assert_read(&[
            ("1982", "1982-01-01 00:00:00.000"),
            ("2014-01", "2014-01-01 00:00:00.000"),
            ("2014-02-30", "2014-03-02 00:00:00.000"),
            ("2014-01-06T10:30", "2014-01-06 10:30:00.000"),
            ("1982-03T10:00:05.123456Z", "1982-03-01 10:00:05.123"),
            ("2014-01-06T10:00:00.5+02:30", "2014-01-06 07:30:00.500"),
            ("2014-01-06T10:00-0100", "2014-01-06 11:00:00.000"),
            ("2014-01-06T24:00", "2014-01-07 00:00:00.000"),
            ("+002014-01-06", "2014-01-06 00:00:00.000"),
        ]);
        assert_eq!(Time::from_text("-000001-01-01").map(|time| time.civil().year), Some(-1));
    }

    #[test]
    fn a_date_missing_zeros_or_digits_reads_as_v8_reads_it() {
        assert_read(&[
            ("2019-09-1", "2019-09-01 00:00:00.000"),
            ("2014-1-6", "2014-01-06 00:00:00.000"),
            ("202-12-01", "0202-12-01 00:00:00.000"),
            ("0", "2000-01-01 00:00:00.000"),
            ("5", "2001-05-01 00:00:00.000"),
            ("9/1/2019", "2019-09-01 00:00:00.000"),
            ("2019/9/1", "2019-09-01 00:00:00.000"),
            ("1/2/49", "2049-01-02 00:00:00.000"),
            ("1/2/50", "1950-01-02 00:00:00.000"),
        ]);
    }

    #[test]
    fn a_named_month_leaves_the_day_and_the_year_in_either_order() {
        assert_read(&[
            ("Sep 1, 2019", "2019-09-01 00:00:00.000"),
            ("Sunday 1 september 2019", "2019-09-01 00:00:00.000"),
            ("2019-Sep-1", "2019-09-01 00:00:00.000"),
            ("Sep 1", "2001-09-01 00:00:00.000"),
        ]);
    }

    #[test]
    fn a_free_form_time_reads_on_either_clock_with_its_time_zone() {
        assert_read(&[
            ("2014-01-06 10:30", "2014-01-06 10:30:00.000"),
            ("1/6/2014 12:15 am", "2014-01-06 00:15:00.000"),
            ("1/6/2014 2:30:05.25 PM", "2014-01-06 14:30:05.250"),
            ("6 Jan 2014 10:00 GMT+2", "2014-01-06 08:00:00.000"),
            ("6 Jan 2014 10:00 +02:30 (some place)", "2014-01-06 07:30:00.000"),
            ("6 Jan 2014 10:00 PST", "2014-01-06 18:00:00.000"),
            ("6 Jan 2014 10::", "2014-01-06 10:00:00.000"),
        ]);
    }

    #[test]
    fn a_text_v8_does_not_read_is_no_date() {
        for text in [
            "",
            "soon",
            "2014-13-01",
            "2014-02-32",
            "2014-01-00",
            "2014-01-06T10",
            "2014-01-06T10:60",
            "2014-01-06T10:00:00.",
            "2014-01-06T10:00 UTC",
            "2014-01-06 25:00",
            "1/6/2014 13:00 pm",
            "1/6/2014 soon",
            "week1",
            "1 2 3 4",
            "10:30",
            "1)",
        ] {
            assert_eq!(iso(text), None, "{text}");
        }
    }

    #[test]
    fn a_date_reads_up_to_the_year_10000_and_no_further() {
        assert_eq!(Time::from_text("12/31/10000").map(|time| time.civil().year), Some(10_000));
        assert_eq!(Time::from_text("1/1/10001"), None);
        assert_eq!(Time::from_text("202304"), None);
        assert_eq!(Time::from_text(&"9".repeat(60_000)), None);
    }
}
