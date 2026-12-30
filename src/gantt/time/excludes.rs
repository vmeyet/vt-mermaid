//! The days a gantt task skips, as `excludes`, `includes` and `weekend` name them, and how far they push its end.

use super::date::Time;
use super::date_format::DateFormat;
use crate::error::Error;

/// Most days excluded days may push a task's end, where mermaid's `fixTaskDates` gives up.
const MAX_PUSHED_DAYS: usize = 10_000;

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
    /// Days walked, each a step of `max_steps`.
    pub(crate) steps: usize,
}

impl Excludes {
    /// Walks the days after `start` up to `end`, one at a time as mermaid's `checkTaskDates` does, each excluded day
    /// pushing `end` a day later; refused once that walks `steps_left` days or pushes the end over 10000 days.
    pub(crate) fn push(&self, start: Time, end: Time, format: &DateFormat, steps_left: usize) -> Result<Pushed, Error> {
        let mut pushed = Pushed { end, drawn_end: None, steps: 0 };
        if self.excluded.is_empty() {
            return Ok(pushed);
        }
        let (mut day, mut excluded, mut pushed_days) = (start.add_days(1)?, false, 0);
        while day <= pushed.end {
            if pushed.steps == steps_left {
                return Err(Error::TooComplex);
            }
            if !excluded {
                pushed.drawn_end = Some(pushed.end);
            }
            excluded = self.excludes(day, format);
            if excluded {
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

    /// Whether `day` is skipped, as mermaid's `isInvalidDate` tells: a day written as `includes` names it is kept,
    /// else the weekend, a weekday named, or the day written as `dateFormat` or as `YYYY-MM-DD` is skipped.
    fn excludes(&self, day: Time, format: &DateFormat) -> bool {
        let civil = day.civil();
        let written = [format.write(day), format!("{:0>4}-{:02}-{:02}", civil.year, civil.month, civil.day)];
        let names = |words: &[String]| written.iter().any(|date| words.contains(date));
        if names(&self.included) {
            return false;
        }
        let weekend = match self.weekend {
            Weekend::Friday => [5, 6],
            Weekend::Saturday => [6, 0],
        };
        let weekday = day.weekday_name().to_ascii_lowercase();
        (self.excluded.iter().any(|word| word == "weekends") && weekend.contains(&day.weekday()))
            || self.excluded.contains(&weekday)
            || names(&self.excluded)
    }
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

    fn push(excludes: &Excludes, start: &str, end: &str) -> Result<(i64, Option<i64>), Error> {
        let pushed = excludes.push(at(start), at(end), &DateFormat::new("YYYY-MM-DD").unwrap(), usize::MAX)?;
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
        let format = DateFormat::new("YYYY-MM-DD HH:mm").unwrap();
        let pushed =
            excludes("2014-01-04", "", Weekend::Saturday).push(at("2014-01-03T10:00"), at("2014-01-06T10:00"), &format, usize::MAX);
        assert_eq!(pushed.map(|pushed| pushed.end.millis()), Ok(1_389_088_800_000));
    }

    #[test]
    fn no_excluded_day_walks_nothing() {
        let pushed = Excludes::default().push(at("2014-01-03"), at("2014-01-06"), &DateFormat::new("YYYY-MM-DD").unwrap(), 0);
        assert_eq!(pushed, Ok(Pushed { end: at("2014-01-06"), drawn_end: None, steps: 0 }));
    }

    #[test]
    fn every_day_excluded_is_refused_after_10000_days_as_mermaid() {
        let every_day = excludes("sunday monday tuesday wednesday thursday friday saturday", "", Weekend::Saturday);
        assert!(matches!(push(&every_day, "2014-01-03", "2014-01-04"), Err(Error::Invalid { .. })));
    }

    #[test]
    fn the_walk_is_refused_once_it_takes_every_step_left() {
        let format = DateFormat::new("YYYY-MM-DD").unwrap();
        let weekends = excludes("weekends", "", Weekend::Saturday);
        assert_eq!(weekends.push(at("2014-01-03"), at("2014-01-06"), &format, 5).map(|pushed| pushed.steps), Ok(5));
        assert_eq!(weekends.push(at("2014-01-03"), at("2014-01-06"), &format, 4), Err(Error::TooComplex));
    }
}
