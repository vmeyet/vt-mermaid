//! The days a gantt task skips, as `excludes`, `includes` and `weekend` name them, and how far they push its end.

use std::collections::hash_map::Entry;
use std::collections::{HashMap, HashSet};

use super::date::{DAY, Time, WEEKDAYS};
use super::date_format::DateFormat;
use crate::error::Error;

/// Most days excluded days may push a task's end, where mermaid's `fixTaskDates` gives up.
const MAX_PUSHED_DAYS: usize = 10_000;

/// Fewest days left to walk worth finding all the days a year skips, never more work than walking them.
const WORTH_A_YEAR: i64 = 366;

/// Fewest digits of the seconds since 1970 of a day from [`EPOCH_YEAR`] on.
const EPOCH_DIGITS: usize = 8;
const EPOCH_YEAR: i64 = 1971;

/// The day a weekend starts on, as `weekend` sets it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub(crate) enum Weekend {
    Friday,
    #[default]
    Saturday,
}

/// The days `excludes` names and those `includes` keeps, each a word as mermaid's db lowercases and splits them.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub(crate) struct Excludes {
    pub(crate) excluded: Vec<String>,
    pub(crate) included: Vec<String>,
    pub(crate) weekend: Weekend,
}

/// A task's end once excluded days push it, and the end drawn: the end before the first excluded day pushed it,
/// none when no day was walked.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Pushed {
    pub(crate) end: Time,
    pub(crate) drawn_end: Option<Time>,
    /// Days walked, each a step of [`MAX_STEPS`](crate::MAX_STEPS).
    pub(crate) steps: usize,
}

/// The days [`Excludes`] skips, its words made quick to look a day up in.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct SkippedDays {
    /// Whether each day of the week is skipped, from Sunday.
    weekdays: [bool; 7],
    /// Both sorted.
    excluded: Vec<String>,
    included: Vec<String>,
    /// How a day may be named: as `dateFormat` writes it, or as `YYYY-MM-DD`.
    formats: Vec<DateFormat>,
    /// Every 2 and 4 bytes in a row in a word that may end a year.
    year_ends: HashSet<Vec<u8>>,
    /// Whether a word holds [`EPOCH_DIGITS`] in a row.
    epoch: bool,
}

/// What tells which days a year has: two years alike have the same days of the week on the same dates.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
struct YearKind {
    first_weekday: i64,
    days: i64,
}

impl YearKind {
    fn of(day: Time) -> Self {
        let before = day.day_of_year() - 1;
        let weekday = i64::try_from(day.weekday()).unwrap_or_default();
        Self { first_weekday: (weekday - before).rem_euclid(7), days: before + day.days_left_in_year() }
    }
}

impl SkippedDays {
    pub(crate) fn new(excludes: &Excludes, format: &DateFormat) -> Result<Self, Error> {
        let sorted = |words: &[String]| {
            let mut words = words.to_vec();
            words.sort_unstable();
            words
        };
        let excluded = |word: &str| excludes.excluded.iter().any(|excluded| excluded == word);
        let weekend = match excludes.weekend {
            Weekend::Friday => [5, 6],
            Weekend::Saturday => [6, 0],
        };
        let weekends = excluded("weekends");
        let iso = DateFormat::new("YYYY-MM-DD")?;
        let words = excludes.excluded.iter().chain(&excludes.included);
        Ok(Self {
            weekdays: std::array::from_fn(|day| excluded(&WEEKDAYS[day].to_ascii_lowercase()) || (weekends && weekend.contains(&day))),
            excluded: sorted(&excludes.excluded),
            included: sorted(&excludes.included),
            year_ends: words.clone().flat_map(|word| year_ends(word)).collect(),
            epoch: words.clone().any(|word| word.as_bytes().windows(EPOCH_DIGITS).any(|digits| digits.iter().all(u8::is_ascii_digit))),
            formats: if *format == iso { vec![iso] } else { vec![format.clone(), iso] },
        })
    }

    /// What mermaid's `checkTaskDates` makes of a task's end by walking the days after `start` up to `end`, each skipped
    /// day pushing `end` a day later; refused once that walks `steps_left` days or pushes the end over 10000 days.
    pub(crate) fn push(&self, start: Time, end: Time, steps_left: usize) -> Result<Pushed, Error> {
        let mut pushed = Pushed { end, drawn_end: None, steps: 0 };
        if self.excluded.is_empty() {
            return Ok(pushed);
        }
        let mut years = YearsMet { skipped_days: self, skipped: HashMap::new(), looked_up: None };
        let (mut day, mut skipped, mut pushed_days) = (start.add_days(1)?, false, 0);
        while day <= pushed.end {
            let left = (pushed.end.millis() - day.millis()) / DAY + 1;
            let kept = if left < WORTH_A_YEAR { None } else { years.kept_days(day) };
            let walked = kept.unwrap_or_default().max(1);
            let steps = usize::try_from(walked).unwrap_or(usize::MAX);
            if steps > steps_left - pushed.steps {
                return Err(Error::TooComplex);
            }
            if !skipped || walked > 1 {
                pushed.drawn_end = Some(pushed.end);
            }
            skipped = kept.map_or_else(|| self.skips(day), |kept| kept == 0);
            if skipped {
                pushed_days += 1;
                if pushed_days > MAX_PUSHED_DAYS {
                    return Err(Error::Invalid { reason: format!("excludes leave no day in the {MAX_PUSHED_DAYS} days after a task") });
                }
                pushed.end = pushed.end.add_days(1)?;
            }
            pushed.steps += steps;
            day = day.add_days(walked)?;
        }
        Ok(pushed)
    }

    /// Whether a word may name a day by a year that is `day`'s, or by its seconds since 1970.
    fn may_name_year(&self, day: Time) -> bool {
        let epoch_named = self.epoch || day.civil().year < EPOCH_YEAR;
        let year_named = |year: String| year_end(&year).is_none_or(|end| self.year_ends.contains(end));
        self.formats.iter().any(|format| (format.writes_epoch() && epoch_named) || format.year_written(day).is_some_and(year_named))
    }

    /// The days of the year skipped in `day`'s year, at its time of day; none when the year goes past the dates held.
    fn skipped_in_year(&self, day: Time, days: i64) -> Option<Vec<i64>> {
        let today = day.day_of_year();
        let year: Vec<Time> = (1..=days).map(|other| day.add_days(other - today).ok()).collect::<Option<_>>()?;
        Some((1..).zip(year).filter(|&(_, other)| self.skips(other)).map(|(other, _)| other).collect())
    }

    /// Whether `day` is skipped, as mermaid's `isInvalidDate` tells: a weekday skipped, or a day `excludes` names, unless
    /// `includes` names it.
    fn skips(&self, day: Time) -> bool {
        let named = |words: &[String]| !words.is_empty() && self.formats.iter().any(|format| format.writes_one_of(words, day));
        (self.weekdays[day.weekday()] || named(&self.excluded)) && !named(&self.included)
    }
}

/// What one walk found of the years it went through.
struct YearsMet<'a> {
    skipped_days: &'a SkippedDays,
    /// The days skipped in each kind of year.
    skipped: HashMap<YearKind, Vec<i64>>,
    /// The last year found to have to be looked up day by day.
    looked_up: Option<i64>,
}

impl YearsMet<'_> {
    /// The days from `day` to the next one skipped or to the end of its year; none when they have to be looked up one at
    /// a time, as a word may name a day of that very year.
    fn kept_days(&mut self, day: Time) -> Option<i64> {
        let year = day.civil().year;
        if self.looked_up == Some(year) {
            return None;
        }
        if self.skipped_days.may_name_year(day) {
            self.looked_up = Some(year);
            return None;
        }
        let kind = YearKind::of(day);
        if let Entry::Vacant(year) = self.skipped.entry(kind) {
            year.insert(self.skipped_days.skipped_in_year(day, kind.days)?);
        }
        let (skipped, today) = (&self.skipped[&kind], day.day_of_year());
        let next = skipped.get(skipped.partition_point(|&other| other < today));
        Some(next.map_or_else(|| day.days_left_in_year(), |next| next - today))
    }
}

/// The bytes a year ends with that [`SkippedDays`] looks up: 2 of a year on 2 digits, 4 of a whole one.
fn year_end(year: &str) -> Option<&[u8]> {
    year.as_bytes().last_chunk::<4>().map(<[u8; 4]>::as_slice).or_else(|| year.as_bytes().last_chunk::<2>().map(<[u8; 2]>::as_slice))
}

fn year_ends(word: &str) -> impl Iterator<Item = Vec<u8>> {
    let ends = |length| word.as_bytes().windows(length).filter(|end| end.last().is_some_and(u8::is_ascii_digit));
    ends(4).chain(ends(2)).map(<[u8]>::to_vec)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(iso: &str) -> Time {
        Time::from_text(iso).unwrap()
    }

    fn excludes(excluded: &str, included: &str, weekend: Weekend) -> Excludes {
        let words = |text: &str| text.split_whitespace().map(str::to_owned).collect();
        Excludes { excluded: words(excluded), included: words(included), weekend }
    }

    fn skipped(excludes: &Excludes, format: &str) -> SkippedDays {
        SkippedDays::new(excludes, &DateFormat::new(format).unwrap()).unwrap()
    }

    fn push(excludes: &Excludes, start: &str, end: &str) -> Result<(i64, Option<i64>), Error> {
        let pushed = skipped(excludes, "YYYY-MM-DD").push(at(start), at(end), usize::MAX)?;
        Ok((pushed.end.millis(), pushed.drawn_end.map(Time::millis)))
    }

    #[test]
    fn excluded_weekends_push_the_end_past_them_as_mermaid() {
        let weekends = excludes("weekends", "", Weekend::Saturday);
        assert_eq!(push(&weekends, "2014-01-03", "2014-01-06"), Ok((1_389_139_200_000, Some(1_389_139_200_000))));
        assert_eq!(push(&weekends, "2014-01-03", "2014-01-05"), Ok((1_389_052_800_000, Some(1_389_052_800_000))));
    }

    #[test]
    fn a_task_ending_on_an_excluded_day_is_drawn_to_its_end_before_the_push() {
        assert_eq!(
            push(&excludes("weekends", "", Weekend::Saturday), "2014-01-03", "2014-01-04"),
            Ok((1_388_966_400_000, Some(1_388_793_600_000)))
        );
    }

    #[test]
    fn a_weekend_starting_on_friday_skips_friday_and_saturday() {
        assert_eq!(
            push(&excludes("weekends", "", Weekend::Friday), "2014-01-01", "2014-01-04"),
            Ok((1_388_966_400_000, Some(1_388_966_400_000)))
        );
    }

    #[test]
    fn an_included_day_is_kept_and_weekdays_and_dates_named_are_skipped() {
        assert_eq!(
            push(&excludes("weekends", "2014-01-04", Weekend::Saturday), "2014-01-03", "2014-01-06"),
            Ok((1_389_052_800_000, Some(1_389_052_800_000)))
        );
        assert_eq!(
            push(&excludes("monday 2014-01-08", "", Weekend::Saturday), "2014-01-03", "2014-01-08"),
            Ok((1_389_312_000_000, Some(1_389_312_000_000)))
        );
    }

    #[test]
    fn a_day_written_as_the_date_format_names_it_is_skipped() {
        let named = skipped(&excludes("04/01/2014", "", Weekend::Saturday), "DD/MM/YYYY");
        let pushed = named.push(at("2014-01-03T10:00"), at("2014-01-06T10:00"), usize::MAX);
        assert_eq!(pushed.map(|pushed| pushed.end.millis()), Ok(1_389_088_800_000));
    }

    #[test]
    fn no_excluded_day_walks_nothing() {
        let pushed = skipped(&Excludes::default(), "YYYY-MM-DD").push(at("2014-01-03"), at("2014-01-06"), 0);
        assert_eq!(pushed, Ok(Pushed { end: at("2014-01-06"), drawn_end: None, steps: 0 }));
    }

    #[test]
    fn every_day_excluded_is_refused_after_10000_days_as_mermaid() {
        let every_day = excludes("sunday monday tuesday wednesday thursday friday saturday", "", Weekend::Saturday);
        assert!(matches!(push(&every_day, "2014-01-03", "2014-01-04"), Err(Error::Invalid { .. })));
    }

    #[test]
    fn the_walk_is_refused_once_it_takes_every_step_left() {
        let weekends = skipped(&excludes("weekends", "", Weekend::Saturday), "YYYY-MM-DD");
        assert_eq!(weekends.push(at("2014-01-03"), at("2014-01-06"), 5).map(|pushed| pushed.steps), Ok(5));
        assert_eq!(weekends.push(at("2014-01-03"), at("2014-01-06"), 4), Err(Error::TooComplex));
    }

    #[test]
    fn days_passed_over_at_once_count_as_steps() {
        let christmas = skipped(&excludes("2014-12-25", "", Weekend::Saturday), "YYYY-MM-DD");

        assert_eq!(christmas.push(at("0202-12-01"), at("2024-12-01"), 665_474).map(|pushed| pushed.steps), Ok(665_474));
        assert_eq!(christmas.push(at("0202-12-01"), at("2024-12-01"), 665_473), Err(Error::TooComplex));
    }

    /// Mermaid's walk as it is written, one day at a time, each written out to be compared.
    fn walked_day_by_day(excludes: &Excludes, start: Time, end: Time, format: &DateFormat, steps_left: usize) -> Result<Pushed, Error> {
        let skips = |day: Time| {
            let civil = day.civil();
            let written = [format.write(day), format!("{:0>4}-{:02}-{:02}", civil.year, civil.month, civil.day)];
            let names = |words: &[String]| written.iter().any(|date| words.contains(date));
            let weekend = if excludes.weekend == Weekend::Friday { [5, 6] } else { [6, 0] };
            let weekends = excludes.excluded.iter().any(|word| word == "weekends") && weekend.contains(&day.weekday());
            !names(&excludes.included)
                && (weekends || excludes.excluded.contains(&day.weekday_name().to_ascii_lowercase()) || names(&excludes.excluded))
        };
        let mut pushed = Pushed { end, drawn_end: None, steps: 0 };
        if excludes.excluded.is_empty() {
            return Ok(pushed);
        }
        let (mut day, mut skipped, mut pushed_days) = (start.add_days(1)?, false, 0);
        while day <= pushed.end {
            if pushed.steps == steps_left {
                return Err(Error::TooComplex);
            }
            if !skipped {
                pushed.drawn_end = Some(pushed.end);
            }
            skipped = skips(day);
            if skipped {
                pushed_days += 1;
                if pushed_days > MAX_PUSHED_DAYS {
                    return Err(Error::Invalid { reason: format!("excludes leave no day in the {MAX_PUSHED_DAYS} days after a task") });
                }
                pushed.end = pushed.end.add_days(1)?;
            }
            pushed.steps += 1;
            day = day.add_days(1)?;
        }
        Ok(pushed)
    }

    /// The numbers a fixed seed gives, each under the bound asked.
    struct Draw(u64);

    impl Draw {
        fn under(&mut self, bound: u64) -> u64 {
            self.0 = self.0.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1_442_695_040_888_963_407);
            (self.0 >> 33) % bound
        }

        fn of<'t>(&mut self, words: &[&'t str]) -> &'t str {
            words[usize::try_from(self.under(words.len() as u64)).unwrap()]
        }
    }

    fn agree_on_random_walks(walks: usize, seed: u64) {
        const FORMATS: [&str; 17] = [
            "YYYY-MM-DD",
            "DD/MM/YYYY",
            "D.M.YY",
            "MM-DD",
            "DD",
            "YYYY",
            "YY",
            "HH:mm",
            "X",
            "x",
            "YYYY-MM-DD HH:mm",
            "d Do",
            "MMM D",
            "X MM",
            "DDMMYYYY",
            "Do MMMM YY dddd",
            "",
        ];
        const NAMED: [&str; 8] = ["weekends", "monday", "friday", "sunday", "weekdays", "14", "2014", "0"];
        const SPANS: [u64; 5] = [3, 40, 400, 4_000, 40_000];
        let mut draw = Draw(seed);
        for _ in 0..walks {
            let format = DateFormat::new(draw.of(&FORMATS)).unwrap();
            let years = if draw.under(8) == 0 { 20_000 } else { 30 };
            let first_year = if years == 30 { 2_000 } else { -10_000 };
            let from = Time::year_start(first_year + i64::try_from(draw.under(years)).unwrap()).unwrap();
            let days = i64::try_from(draw.under(366)).unwrap();
            let start = Time::from_millis(from.millis() + days * DAY + i64::try_from(draw.under(3)).unwrap() * DAY / 3).unwrap();
            let span = SPANS[usize::try_from(draw.under(5)).unwrap()];
            let third_days = i64::try_from(draw.under(3 * span)).unwrap();
            let Some(end) = Time::from_millis(start.millis() + third_days * DAY / 3) else { continue };
            let mut words = |most: u64| -> Vec<String> {
                (0..draw.under(most + 1))
                    .map(|_| {
                        let near = Time::from_millis(start.millis() + i64::try_from(draw.under(span + 9)).unwrap() * DAY).unwrap_or(start);
                        match draw.under(4) {
                            0 => draw.of(&NAMED).to_owned(),
                            1 => DateFormat::new("YYYY-MM-DD").unwrap().write(near),
                            _ => format.write(near).to_lowercase(),
                        }
                    })
                    .collect()
            };
            let (excluded, included) = (words(5), words(2));
            let weekend = if draw.under(2) == 0 { Weekend::Friday } else { Weekend::Saturday };
            let steps = if draw.under(4) == 0 { usize::try_from(draw.under(span + 5)).unwrap() } else { usize::MAX };
            let excludes = Excludes { excluded, included, weekend };

            assert_eq!(
                SkippedDays::new(&excludes, &format).unwrap().push(start, end, steps),
                walked_day_by_day(&excludes, start, end, &format, steps),
                "{excludes:?} {format:?} {start:?} {end:?} {steps}"
            );
        }
    }

    #[test]
    fn a_year_passed_over_whole_after_a_skipped_day_is_drawn_to_the_end_pushed() {
        let new_year_eve = excludes("2015-12-31", "", Weekend::Saturday);
        let end = at("2016-12-31").millis();
        assert_eq!(push(&new_year_eve, "2015-12-30", "2016-12-30"), Ok((end, Some(end))));
    }

    #[test]
    fn a_day_named_by_its_seconds_since_1970_is_skipped_after_a_year_like_its_own() {
        let new_year = skipped(&excludes("1420070400", "", Weekend::Saturday), "X");
        let pushed = new_year.push(at("2008-06-01"), at("2018-06-01"), usize::MAX);
        assert_eq!(pushed.map(|pushed| pushed.end), Ok(at("2018-06-02")));
    }

    #[test]
    fn every_walk_ends_as_the_walk_day_by_day_does() {
        agree_on_random_walks(300, 1);
    }
}
