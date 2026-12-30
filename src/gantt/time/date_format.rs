//! mermaid's `dateFormat`: dates read as `dayjs(text, format, true)` reads them and written as dayjs's `format` writes
//! them, with the `customParseFormat` and `advancedFormat` plugins mermaid loads.

use std::ops::RangeInclusive;

use super::date::{Civil, Time, month_name};
use crate::error::Error;

/// A `dateFormat`, read once into how it reads a date and how it writes one.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct DateFormat {
    reading: Reading,
    writing: Vec<Piece>,
    /// Fewest and most characters it writes, counted once: each date read is held to them.
    lengths: RangeInclusive<usize>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum Reading {
    /// `X` or `x` alone: a whole number of units this many milliseconds long.
    Unix(i64),
    Fields(Vec<Step>),
}

/// What reading does at each token: skip as many characters as a literal holds, or read a field where its pattern
/// first matches.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Step {
    Skip(usize),
    Read(Read, Pattern),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Read {
    /// `A` or `a`: the afternoon when it reads as written here.
    Meridiem(&'static str),
    /// `S`, `SS` or `SSS`: milliseconds, this many to a unit read.
    Milli(i64),
    Second,
    Minute,
    Hour,
    Day,
    Ordinal,
    Month,
    /// `MMM` or `MMMM`: the month's name, cut to this many letters.
    MonthName(Option<usize>),
    Year2,
    Year4,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Pattern {
    Digits {
        min: usize,
        max: usize,
    },
    /// Digits, then letters or anything else but a separator: `\d*[^-_:/,()\s\d]+`.
    Word,
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum Piece {
    Text(String),
    Field(Write),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Write {
    /// A number, padded with zeros to this many digits.
    Number(Part, usize),
    Year2,
    /// The month's name, cut to this many letters.
    MonthName(Option<usize>),
    Weekday,
    /// The day's name, cut to this many letters.
    WeekdayName(Option<usize>),
    Ordinal,
    UpperMeridiem,
    LowerMeridiem,
    UnixSeconds,
    UnixMillis,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Part {
    Year,
    Month,
    Day,
    Hour,
    Hour12,
    Minute,
    Second,
    Milli,
}

/// The fields read so far; dayjs reads none as falsy, so a field read as 0 counts as unread too.
#[derive(Debug, Clone, Copy, Default)]
struct Fields {
    year: Option<i64>,
    month: Option<i64>,
    day: Option<i64>,
    hour: Option<i64>,
    minute: Option<i64>,
    second: Option<i64>,
    milli: Option<i64>,
    afternoon: Option<bool>,
}

/// Characters of the longest tokens, `YYYY` and `MMMM` among them: a longer run of a letter is several.
const LONGEST_TOKEN: usize = 4;
/// Most characters one field writes: `x` before 1970, `-315537897600000` at the earliest.
const WIDEST_FIELD: usize = 16;

impl DateFormat {
    /// The format `text` names, its spaces around left out; refused when it holds a token dayjs reads or writes and
    /// that is not ported: `Q`, `w`, `W`, `z`, `Z`, `k`, `L`, `l` or a lone `Y`.
    pub(crate) fn new(text: &str) -> Result<Self, Error> {
        let text = text.trim();
        let reading = match text {
            "X" => Reading::Unix(1000),
            "x" => Reading::Unix(1),
            _ => Reading::Fields(reading(text)?),
        };
        let writing = writing(text)?;
        let lengths = lengths(&writing);
        Ok(Self { reading, writing, lengths })
    }

    /// The moment `text` names, read strictly: none unless writing that moment gives `text` back, and none from no text,
    /// as dayjs reads none.
    pub(crate) fn read(&self, text: &str) -> Option<Time> {
        if text.is_empty() || !self.lengths.contains(&text.chars().count()) {
            return None;
        }
        let time = match &self.reading {
            Reading::Unix(unit) => text.parse::<i64>().ok()?.checked_mul(*unit).and_then(Time::from_millis)?,
            Reading::Fields(steps) => Time::from_civil(read_fields(steps, text)?)?,
        };
        (self.write(time) == text).then_some(time)
    }

    /// Whether it is `X` or `x` alone, under which mermaid reads a task's start as milliseconds, whatever the unit.
    pub(crate) fn is_timestamp(&self) -> bool {
        matches!(self.reading, Reading::Unix(_))
    }

    pub(crate) fn write(&self, time: Time) -> String {
        let civil = time.civil();
        self.writing.iter().fold(String::new(), |written, piece| match piece {
            Piece::Text(text) => written + text,
            Piece::Field(field) => written + &field.write(time, civil),
        })
    }
}

/// Fewest and most characters `writing` writes.
fn lengths(writing: &[Piece]) -> RangeInclusive<usize> {
    writing.iter().fold(0..=0, |lengths, piece| match piece {
        Piece::Text(text) => {
            let length = text.chars().count();
            lengths.start() + length..=lengths.end() + length
        }
        Piece::Field(_) => *lengths.start()..=lengths.end() + WIDEST_FIELD,
    })
}

/// customParseFormat's steps: brackets and runs of separators are skipped by length, and characters no token
/// names are dropped without being skipped.
fn reading(format: &str) -> Result<Vec<Step>, Error> {
    let chars: Vec<char> = format.chars().collect();
    let mut steps = Vec::new();
    let mut at = 0;
    while let Some(&first) = chars.get(at) {
        let rest = &chars[at..];
        let run = rest.iter().take(LONGEST_TOKEN).take_while(|&&c| c == first).count();
        let (taken, step) = if let Some(close) = reading_bracket(rest) {
            (close + 1, Some(Step::Skip(close - 1)))
        } else if is_separator(first) {
            let separators = rest.iter().take_while(|&&c| is_separator(c)).count();
            (separators, Some(Step::Skip(separators)))
        } else {
            let (taken, read) = match (first, run) {
                ('A', _) => (1, Some((Read::Meridiem("PM"), Pattern::Word))),
                ('a', _) => (1, Some((Read::Meridiem("pm"), Pattern::Word))),
                ('Y', 4..) => (4, Some((Read::Year4, digits(4, 4)))),
                ('Y', 2..) => (2, Some((Read::Year2, digits(2, 2)))),
                ('M', 1 | 2) => (run, Some((Read::Month, digits(run, 2)))),
                ('M', 3) => (3, Some((Read::MonthName(Some(3)), Pattern::Word))),
                ('M', _) => (4, Some((Read::MonthName(None), Pattern::Word))),
                ('D', _) if rest.get(1) == Some(&'o') => (2, Some((Read::Ordinal, Pattern::Word))),
                ('D', _) => (run.min(2), Some((Read::Day, digits(run.min(2), 2)))),
                ('h' | 'H', _) => (run.min(2), Some((Read::Hour, digits(1, 2)))),
                ('m', _) => (run.min(2), Some((Read::Minute, digits(1, 2)))),
                ('s', _) => (run.min(2), Some((Read::Second, digits(1, 2)))),
                ('S', _) => (run.min(3), Some((Read::Milli([100, 10, 1][run.min(3) - 1]), digits(run.min(3), run.min(3))))),
                ('Y' | 'Q' | 'w' | 'z' | 'Z' | 'L' | 'l', _) => return Err(not_ported(first, format)),
                _ => (1, None),
            };
            (taken, read.map(|(read, pattern)| Step::Read(read, pattern)))
        };
        steps.extend(step);
        at += taken;
    }
    Ok(steps)
}

/// The pieces dayjs writes: advancedFormat's tokens first, then dayjs's own in the text between them.
fn writing(format: &str) -> Result<Vec<Piece>, Error> {
    let chars: Vec<char> = format.chars().collect();
    let brackets = up_to_last_close(&chars);
    let mut pieces = Vec::new();
    let mut text = String::new();
    let mut at = 0;
    while let Some(&first) = chars.get(at) {
        let rest = &chars[at..];
        let (taken, field) = match (first, writing_bracket(brackets.get(at..).unwrap_or_default())) {
            (_, Some(close)) => (close + 1, None),
            ('D', _) if rest.get(1) == Some(&'o') => (2, Some(Write::Ordinal)),
            ('X', _) => (1, Some(Write::UnixSeconds)),
            ('x', _) => (1, Some(Write::UnixMillis)),
            ('Q' | 'w' | 'W' | 'z' | 'k', _) => return Err(not_ported(first, format)),
            _ => (1, None),
        };
        match field {
            Some(field) => {
                pieces.extend(base_writing(&text, format)?);
                pieces.push(Piece::Field(field));
                text.clear();
            }
            None => text.extend(&rest[..taken]),
        }
        at += taken;
    }
    pieces.extend(base_writing(&text, format)?);
    Ok(pieces)
}

fn base_writing(text: &str, format: &str) -> Result<Vec<Piece>, Error> {
    let chars: Vec<char> = text.chars().collect();
    let brackets = up_to_last_close(&chars);
    let mut pieces = Vec::new();
    let mut at = 0;
    while let Some(&first) = chars.get(at) {
        let rest = &chars[at..];
        let run = rest.iter().take(LONGEST_TOKEN).take_while(|&&c| c == first).count();
        if let Some(close) = writing_bracket(brackets.get(at..).unwrap_or_default()) {
            pieces.push(Piece::Text(rest[1..close].iter().collect()));
            at += close + 1;
            continue;
        }
        let (taken, piece) = match (first, run) {
            ('Y', 4..) => (4, Piece::Field(Write::Number(Part::Year, 4))),
            ('Y', 2..) => (2, Piece::Field(Write::Year2)),
            ('M', 1 | 2) => (run, Piece::Field(Write::Number(Part::Month, run))),
            ('M', 3) => (3, Piece::Field(Write::MonthName(Some(3)))),
            ('M', _) => (4, Piece::Field(Write::MonthName(None))),
            ('D', _) => (run.min(2), Piece::Field(Write::Number(Part::Day, run.min(2)))),
            ('d', 1) => (1, Piece::Field(Write::Weekday)),
            ('d', 2 | 3) => (run, Piece::Field(Write::WeekdayName(Some(run)))),
            ('d', _) => (4, Piece::Field(Write::WeekdayName(None))),
            ('H', _) => (run.min(2), Piece::Field(Write::Number(Part::Hour, run.min(2)))),
            ('h', _) => (run.min(2), Piece::Field(Write::Number(Part::Hour12, run.min(2)))),
            ('m', _) => (run.min(2), Piece::Field(Write::Number(Part::Minute, run.min(2)))),
            ('s', _) => (run.min(2), Piece::Field(Write::Number(Part::Second, run.min(2)))),
            ('a', _) => (1, Piece::Field(Write::LowerMeridiem)),
            ('A', _) => (1, Piece::Field(Write::UpperMeridiem)),
            ('S', 3..) => (3, Piece::Field(Write::Number(Part::Milli, 3))),
            ('Z', _) => return Err(not_ported(first, format)),
            _ => (1, Piece::Text(first.into())),
        };
        pieces.push(piece);
        at += taken;
    }
    Ok(pieces)
}

/// Where `[text]` closes, as `\[[^[]*\]` finds it: at the last `]` before the next `[`.
fn reading_bracket(chars: &[char]) -> Option<usize> {
    let inside = chars.strip_prefix(&['['])?;
    let end = inside.iter().position(|&c| c == '[').unwrap_or(inside.len());
    inside[..end].iter().rposition(|&c| c == ']').map(|close| close + 1)
}

/// The part of `chars` brackets close in: past its last `]` none does, however many open.
fn up_to_last_close(chars: &[char]) -> &[char] {
    &chars[..chars.iter().rposition(|&c| c == ']').map_or(0, |close| close + 1)]
}

/// Where `[text]` closes, as `\[([^\]]+)]` finds it: at the first `]`, with at least one character before it.
fn writing_bracket(chars: &[char]) -> Option<usize> {
    chars.strip_prefix(&['['])?.iter().position(|&c| c == ']').filter(|&close| close > 0).map(|close| close + 1)
}

const fn digits(min: usize, max: usize) -> Pattern {
    Pattern::Digits { min, max }
}

fn is_separator(c: char) -> bool {
    "-_:/.,()".contains(c) || c.is_whitespace()
}

fn not_ported(token: char, format: &str) -> Error {
    Error::Invalid { reason: format!("the dateFormat {format} holds {token}, a token not read") }
}

/// The fields `text` holds, as customParseFormat reads them: each where its pattern first matches past the
/// literals skipped, taken out of the text once read.
fn read_fields(steps: &[Step], text: &str) -> Option<Civil> {
    let mut input: Vec<char> = text.chars().collect();
    let mut start = 0;
    let mut fields = Fields::default();
    for &step in steps {
        match step {
            Step::Skip(length) => start += length,
            Step::Read(read, pattern) => {
                let part = input.get(start..).unwrap_or_default();
                let (at, length) = pattern.find(part)?;
                fields = fields.with(read, &part[at..at + length].iter().collect::<String>())?;
                input.drain(start + at..start + at + length);
            }
        }
    }
    Some(fields.civil())
}

/// Whether days written are among words, told without writing each day whole.
impl DateFormat {
    /// The first year `time` is written with, on 2 digits or whole; none when the format writes no year.
    pub(crate) fn year_written(&self, time: Time) -> Option<String> {
        let year = self.writing.iter().find_map(|piece| match piece {
            Piece::Field(field @ (Write::Number(Part::Year, _) | Write::Year2)) => Some(*field),
            _ => None,
        })?;
        Some(year.write(time, time.civil()))
    }

    /// Whether it writes the seconds or milliseconds since 1970, which no two days share.
    pub(crate) fn writes_epoch(&self) -> bool {
        self.writing.iter().any(|piece| matches!(piece, Piece::Field(Write::UnixSeconds | Write::UnixMillis)))
    }

    /// Whether `words`, sorted, hold `time` as written here: written piece by piece, up to the first that no word goes
    /// on with.
    pub(crate) fn writes_one_of(&self, words: &[String], time: Time) -> bool {
        let civil = time.civil();
        let (mut left, mut read) = (words, 0);
        for piece in &self.writing {
            if left.is_empty() {
                return false;
            }
            let field;
            let text = match piece {
                Piece::Text(text) => text,
                Piece::Field(write) => {
                    field = write.write(time, civil);
                    &field
                }
            };
            left = &left[left.partition_point(|word| &word.as_bytes()[read..] < text.as_bytes())..];
            left = &left[..left.partition_point(|word| word.as_bytes()[read..].starts_with(text.as_bytes()))];
            read += text.len();
        }
        left.first().is_some_and(|word| word.len() == read)
    }
}

impl Pattern {
    /// Where the pattern first matches in `chars` and how many it takes, as an unanchored regex search finds it.
    fn find(self, chars: &[char]) -> Option<(usize, usize)> {
        match self {
            Self::Digits { min, max } => (0..chars.len()).find_map(|at| {
                let digits = chars[at..].iter().take(max).take_while(|c| c.is_ascii_digit()).count();
                (digits >= min).then_some((at, digits))
            }),
            Self::Word => {
                let is_word = |c: &char| !c.is_ascii_digit() && (*c == '.' || !is_separator(*c));
                let word = chars.iter().position(is_word)?;
                let at = chars[..word].iter().rposition(|c| !c.is_ascii_digit()).map_or(0, |before| before + 1);
                Some((at, word - at + chars[word..].iter().take_while(|c| is_word(c)).count()))
            }
        }
    }
}

impl Fields {
    fn with(self, read: Read, value: &str) -> Option<Self> {
        let number = || Some(integer(value));
        Some(match read {
            Read::Meridiem(afternoon) => Self { afternoon: Some(value == afternoon), ..self },
            Read::Milli(scale) => Self { milli: number().map(|units| units * scale), ..self },
            Read::Second => Self { second: number(), ..self },
            Read::Minute => Self { minute: number(), ..self },
            Read::Hour => Self { hour: number(), ..self },
            Read::Day => Self { day: number(), ..self },
            Read::Ordinal => {
                Self { day: Some(integer(value.split(|c: char| !c.is_ascii_digit()).find(|digits| !digits.is_empty())?)), ..self }
            }
            Read::Month => Self { month: number(), ..self },
            Read::MonthName(length) => Self { month: Some((1..=12).find(|&month| cut(month_name(month), length) == value)?), ..self },
            Read::Year2 => Self { year: number().map(|year| year + if year > 68 { 1900 } else { 2000 }), ..self },
            Read::Year4 => Self { year: number(), ..self },
        })
    }

    /// The date `new Date(…)` makes of the fields, the hour moved by `AM` or `PM`; a date the format leaves out is
    /// 1970-01-01, where dayjs takes today's.
    fn civil(self) -> Civil {
        let hour = match (self.afternoon, self.hour) {
            (Some(true), Some(hour)) if hour < 12 => Some(hour + 12),
            (Some(false), Some(12)) => Some(0),
            (_, hour) => hour,
        };
        let year = self.year.filter(|&year| year != 0).unwrap_or(1970);
        Civil {
            year: if (0..=99).contains(&year) { year + 1900 } else { year },
            month: self.month.filter(|&month| month > 0).unwrap_or(1),
            day: self.day.filter(|&day| day != 0).unwrap_or(1),
            hour: hour.unwrap_or(0),
            minute: self.minute.unwrap_or(0),
            second: self.second.unwrap_or(0),
            milli: self.milli.unwrap_or(0),
        }
    }
}

impl Write {
    fn write(self, time: Time, civil: Civil) -> String {
        match self {
            Self::Number(part, width) => format!("{:0>width$}", part.of(civil)),
            Self::Year2 => {
                let year = civil.year.to_string();
                year[year.len().saturating_sub(2)..].to_owned()
            }
            Self::MonthName(length) => cut(month_name(civil.month), length),
            Self::Weekday => time.weekday().to_string(),
            Self::WeekdayName(length) => cut(time.weekday_name(), length),
            Self::Ordinal => ordinal(civil.day),
            Self::UpperMeridiem => (if civil.hour < 12 { "AM" } else { "PM" }).to_owned(),
            Self::LowerMeridiem => (if civil.hour < 12 { "am" } else { "pm" }).to_owned(),
            Self::UnixSeconds => time.millis().div_euclid(1000).to_string(),
            Self::UnixMillis => time.millis().to_string(),
        }
    }
}

impl Part {
    const fn of(self, civil: Civil) -> i64 {
        match self {
            Self::Year => civil.year,
            Self::Month => civil.month,
            Self::Day => civil.day,
            Self::Hour => civil.hour,
            Self::Hour12 if civil.hour % 12 == 0 => 12,
            Self::Hour12 => civil.hour % 12,
            Self::Minute => civil.minute,
            Self::Second => civil.second,
            Self::Milli => civil.milli,
        }
    }
}

/// `name`'s first `length` letters, all of it without one.
fn cut(name: &str, length: Option<usize>) -> String {
    name.chars().take(length.unwrap_or(usize::MAX)).collect()
}

/// The day with its English suffix, as the `en` locale's `ordinal` writes it.
fn ordinal(day: i64) -> String {
    let suffix = match (day % 100, day % 10) {
        (11..=13, _) => "th",
        (_, 1) => "st",
        (_, 2) => "nd",
        (_, 3) => "rd",
        _ => "th",
    };
    format!("{day}{suffix}")
}

/// `digits` as a number, saturating past `i64::MAX` where JavaScript's would grow too large for a date anyway.
fn integer(digits: &str) -> i64 {
    digits.bytes().fold(0_i64, |number, digit| number.saturating_mul(10).saturating_add(i64::from(digit - b'0')))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(iso: &str) -> Time {
        Time::from_text(iso).unwrap()
    }

    fn read(format: &str, text: &str) -> Option<i64> {
        DateFormat::new(format).unwrap().read(text).map(Time::millis)
    }

    fn write(format: &str, iso: &str) -> String {
        DateFormat::new(format).unwrap().write(at(iso))
    }

    #[test]
    fn each_field_reads_as_dayjs_strict_reads_it() {
        assert_eq!(read("YYYY-MM-DD", "2014-01-06"), Some(1_388_966_400_000));
        assert_eq!(read("YYYY-MM-DD HH:mm:ss", "2014-01-06 10:30:05"), Some(1_389_004_205_000));
        assert_eq!(read("DD/MM/YYYY", "06/01/2014"), Some(1_388_966_400_000));
        assert_eq!(read("MMM D, YYYY", "Jan 6, 2014"), Some(1_388_966_400_000));
        assert_eq!(read("MMMM Do YYYY", "January 21st 2014"), Some(1_390_262_400_000));
        assert_eq!(read("hh:mm A", "02:30 PM"), Some(52_200_000));
        assert_eq!(read("h:mm a", "12:15 am"), Some(900_000));
        assert_eq!(read("YY-MM-DD", "14-01-06"), Some(1_388_966_400_000));
        assert_eq!(read("YY-MM-DD", "69-01-06"), Some(-31_104_000_000));
        assert_eq!(read("SSS", "250"), Some(250));
        assert_eq!(read("[Week] YYYY", "Week 2014"), Some(1_388_534_400_000));
    }

    #[test]
    fn a_date_the_format_leaves_out_is_1970_01_01_where_dayjs_takes_today() {
        assert_eq!(read("HH:mm", "10:30"), Some(37_800_000));
        assert_eq!(read("HH:mm:ss", "23:59:59"), Some(86_399_000));
        assert_eq!(read("ss", "05"), Some(5000));
        assert_eq!(read("D", "15"), Some(1_209_600_000));
        assert_eq!(read("MMM", "Feb"), Some(2_678_400_000));
        assert_eq!(read("YYYY", "2014"), Some(1_388_534_400_000));
    }

    #[test]
    fn a_date_reads_only_when_writing_it_gives_the_text_back() {
        for (format, text) in [
            ("YYYY-MM-DD", "2014-1-6"),
            ("YYYY-MM-DD", "2014-02-30"),
            ("YYYY-MM-DD", "2014-01-32"),
            ("YYYY-MM-DD", " 2014-01-06"),
            ("YYYY-MM-DD", "0050-01-01"),
            ("yyyy-mm-dd", "2014-01-06"),
            ("ss.S", "05.3"),
            ("SS", "25"),
            ("MMM", "feb"),
            ("HH:mm", "24:00"),
        ] {
            assert_eq!(read(format, text), None, "{format} {text}");
        }
    }

    #[test]
    fn a_field_is_found_past_characters_no_token_names_as_dayjs_finds_it() {
        assert_eq!(read("YYYY-MM-DDTHH:mm", "2014-01-06T10:30"), Some(1_389_004_200_000));
        assert_eq!(read("ddd YYYY-MM-DD", "Mon 2014-01-06"), Some(1_388_966_400_000));
    }

    #[test]
    fn a_unix_format_reads_a_whole_number_written_as_dayjs_writes_it() {
        assert_eq!(read("X", "1389000000"), Some(1_389_000_000_000));
        assert_eq!(read(" x ", "1389000000123"), Some(1_389_000_000_123));
        assert_eq!(read("x", "-5"), Some(-5));
        for text in ["007", "1.5", "+5", "-0", " 5", "99999999999999999999"] {
            assert_eq!(read("X", text), None, "{text}");
        }
    }

    #[test]
    fn a_text_longer_than_the_format_can_write_is_not_read() {
        assert_eq!(read("x", &"1".repeat(WIDEST_FIELD + 1)), None);
        assert_eq!(read("Do", &format!("{}st", "0".repeat(WIDEST_FIELD))), None);
    }

    #[test]
    fn each_field_writes_as_dayjs_format_writes_it() {
        assert_eq!(
            write("YYYY YY M MM MMM MMMM D DD Do d dd ddd dddd", "2014-01-06T14:05:09.007"),
            "2014 14 1 01 Jan January 6 06 6th 1 Mo Mon Monday"
        );
        assert_eq!(write("H HH h hh a A m mm s ss SSS", "2014-01-06T14:05:09.007"), "14 14 2 02 pm PM 5 05 9 09 007");
        assert_eq!(write("X x [at] S DDo", "2014-01-06T14:05:09.007"), "1389017109 1389017109007 at S 66th");
        assert_eq!(write("h hh a Do", "2014-01-03"), "12 12 am 3rd");
        assert_eq!(write("YYYY YY", "0005-03-01"), "0005 5");
    }

    #[test]
    fn a_day_is_found_among_sorted_words_only_when_written_whole() {
        let format = DateFormat::new("D/M/YYYY").unwrap();
        let found = |words: &[&str], iso| format.writes_one_of(&words.iter().map(|&word| word.to_owned()).collect::<Vec<_>>(), at(iso));

        assert!(found(&["1/1/20", "1/1/2014", "1/1/20145", "11/1/2014"], "2014-01-01"));
        assert!(!found(&["1/1/20", "1/1/20145", "11/1/2014"], "2014-01-01"));
        assert!(!found(&[], "2014-01-01"));
    }

    #[test]
    fn the_year_written_is_the_first_one_the_format_holds() {
        let year = |format: &str| DateFormat::new(format).unwrap().year_written(at("2014-01-06"));

        assert_eq!([year("DD/MM/YYYY YY"), year("YY"), year("MM-DD [YYYY]")], [Some("2014".into()), Some("14".into()), None]);
    }

    #[test]
    fn a_token_dayjs_reads_or_writes_and_not_ported_is_refused() {
        for format in ["YYYY-Q", "w", "W", "YYYY Z", "ZZ", "z", "k", "L", "Y", "YYY"] {
            assert!(matches!(DateFormat::new(format), Err(Error::Invalid { .. })), "{format}");
        }
        assert!(DateFormat::new("[Q] YYYY").is_ok());
    }

    /// Found by fuzzing: a name read with a sign below `0` in it overflowed, read as a number it never is.
    #[test]
    fn a_name_holding_signs_is_read_without_overflowing() {
        assert_eq!(DateFormat::new("MMM").unwrap().read("J#n"), None);
    }

    #[test]
    fn no_text_reads_as_no_date_even_where_the_format_writes_none() {
        assert_eq!(DateFormat::new("").unwrap().read(""), None);
    }
}
