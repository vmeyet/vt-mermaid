//! Calendar arithmetic on milliseconds since 1970 UTC, as dayjs does it in mermaid's gantt run under `TZ=UTC`.

use crate::error::Error;
use crate::source::lexer::until;

const SECOND: i64 = 1000;
const MINUTE: i64 = 60 * SECOND;
const HOUR: i64 = 60 * MINUTE;
pub(crate) const DAY: i64 = 24 * HOUR;
const FIRST_YEAR: i64 = -10_000;
const LAST_YEAR: i64 = 10_000;
const EARLIEST_MILLIS: i64 = days_from_civil(FIRST_YEAR, 1, 1) * DAY;
const LATEST_MILLIS: i64 = days_from_civil(LAST_YEAR + 1, 1, 1) * DAY - 1;
/// Furthest year a month may carry into before its days are counted, so the count never overflows.
const FURTHEST_CARRIED_YEAR: i64 = 4 * LAST_YEAR;

const WEEKDAYS: [&str; 7] = ["Sunday", "Monday", "Tuesday", "Wednesday", "Thursday", "Friday", "Saturday"];
const MONTHS: [&str; 12] =
    ["January", "February", "March", "April", "May", "June", "July", "August", "September", "October", "November", "December"];

/// A moment in milliseconds since 1970-01-01 UTC, within the years -10000 to 10000.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) struct Time(i64);

/// A moment's calendar fields, the month and the day counted from 1.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Civil {
    pub(crate) year: i64,
    pub(crate) month: i64,
    pub(crate) day: i64,
    pub(crate) hour: i64,
    pub(crate) minute: i64,
    pub(crate) second: i64,
    pub(crate) milli: i64,
}

/// How long a task lasts, as mermaid reads `3d` or `1.5h`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Duration {
    amount: f64,
    unit: Unit,
}

/// A unit of time, as dayjs and d3 name them.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Unit {
    Millisecond,
    Second,
    Minute,
    Hour,
    Day,
    Week,
    Month,
    Year,
}

impl Time {
    /// The moment `millis` after 1970-01-01 UTC; none outside the years -10000 to 10000.
    pub(crate) fn from_millis(millis: i64) -> Option<Self> {
        (EARLIEST_MILLIS..=LATEST_MILLIS).contains(&millis).then_some(Self(millis))
    }

    /// The moment `civil` names, a field past its range carried into the next as `new Date(…)` carries it.
    pub(crate) fn from_civil(civil: Civil) -> Option<Self> {
        let Civil { year, month, day, hour, minute, second, milli } = civil;
        let months = i128::from(year) * 12 + i128::from(month) - 1;
        let year = i64::try_from(months.div_euclid(12)).ok().filter(|year| year.abs() <= FURTHEST_CARRIED_YEAR)?;
        let first = days_from_civil(year, i64::try_from(months.rem_euclid(12)).ok()? + 1, 1);
        let days = i128::from(first) + i128::from(day) - 1;
        let millis = days * i128::from(DAY)
            + i128::from(hour) * i128::from(HOUR)
            + i128::from(minute) * i128::from(MINUTE)
            + i128::from(second) * i128::from(SECOND);
        i64::try_from(millis + i128::from(milli)).ok().and_then(Self::from_millis)
    }

    /// The moment an ISO string names as `new Date(text)` reads it: `YYYY`, `YYYY-MM` or `YYYY-MM-DD`, then `THH:mm`,
    /// `:ss` and a fraction.
    pub(crate) fn from_iso(text: &str) -> Option<Self> {
        let (year, rest) = number(text, 4)?;
        let (month, rest) = rest.strip_prefix('-').map_or(Some((1, rest)), |rest| number(rest, 2))?;
        let (day, rest) = rest.strip_prefix('-').map_or(Some((1, rest)), |rest| number(rest, 2))?;
        let date = Civil { year, month, day, hour: 0, minute: 0, second: 0, milli: 0 };
        let civil = match rest.strip_prefix('T') {
            Some(clock) => with_iso_clock(date, clock)?,
            None if rest.is_empty() => date,
            None => return None,
        };
        let valid = (1..=12).contains(&month) && (1..=31).contains(&day) && civil.hour < 24 && civil.minute < 60 && civil.second < 60;
        valid.then_some(civil).and_then(Self::from_civil)
    }

    pub(crate) const fn millis(self) -> i64 {
        self.0
    }

    pub(crate) fn civil(self) -> Civil {
        let (days, millis) = (self.0.div_euclid(DAY), self.0.rem_euclid(DAY));
        let (year, month, day) = civil_from_days(days);
        Civil {
            year,
            month,
            day,
            hour: millis / HOUR,
            minute: millis % HOUR / MINUTE,
            second: millis % MINUTE / SECOND,
            milli: millis % SECOND,
        }
    }

    /// The day of the week, 0 for Sunday to 6 for Saturday.
    pub(crate) fn weekday(self) -> usize {
        usize::try_from((self.0.div_euclid(DAY) + 4).rem_euclid(7)).unwrap_or_default()
    }

    /// The day's English name, as dayjs and d3 write it.
    pub(crate) fn weekday_name(self) -> &'static str {
        WEEKDAYS[self.weekday()]
    }

    /// The day of the year, 1 for January 1st.
    #[cfg(test)]
    pub(crate) fn day_of_year(self) -> i64 {
        self.0.div_euclid(DAY) - days_from_civil(self.civil().year, 1, 1) + 1
    }

    /// Midnight on January 1st of `year`.
    #[cfg(test)]
    pub(crate) fn year_start(year: i64) -> Option<Self> {
        Self::from_civil(Civil { year, month: 1, day: 1, hour: 0, minute: 0, second: 0, milli: 0 })
    }

    /// The first start of a `unit` at this moment or after, weeks starting on the day `week_start` (0 for Sunday).
    #[cfg(test)]
    pub(crate) fn ceil(self, unit: Unit, week_start: i64) -> Option<Self> {
        let Civil { year, month, .. } = self.civil();
        let month_start = |year, month| Self::from_civil(Civil { year, month, day: 1, hour: 0, minute: 0, second: 0, milli: 0 });
        match unit {
            Unit::Week => {
                let day = self.ceil(Unit::Day, week_start)?;
                day.add_days((week_start - i64::try_from(day.weekday()).ok()?).rem_euclid(7)).ok()
            }
            Unit::Month => Some(self).filter(|&time| month_start(year, month) == Some(time)).or_else(|| month_start(year, month + 1)),
            Unit::Year => Some(self).filter(|&time| Self::year_start(year) == Some(time)).or_else(|| Self::year_start(year + 1)),
            fixed => Self::from_millis(ceil_multiple(self.0, fixed.millis())),
        }
    }

    /// The moment `count` units later, a month or a year later landing on the same day of the month.
    #[cfg(test)]
    pub(crate) fn later(self, unit: Unit, count: i64) -> Option<Self> {
        match unit {
            Unit::Month => self.add_months(count).ok(),
            Unit::Year => self.add_months(count.checked_mul(12)?).ok(),
            fixed => fixed.millis().checked_mul(count).and_then(|millis| self.0.checked_add(millis)).and_then(Self::from_millis),
        }
    }

    /// The same time of day `days` days later.
    pub(crate) fn add_days(self, days: i64) -> Result<Self, Error> {
        days.checked_mul(DAY).and_then(|millis| self.0.checked_add(millis)).and_then(Self::from_millis).ok_or_else(out_of_range)
    }

    /// The moment `duration` later, as dayjs's `add` reaches it: days and weeks rounded to whole days, months and years
    /// cut to whole ones, landing on the month's last day when it is shorter, and shorter units cut to the millisecond.
    pub(crate) fn add(self, duration: Duration) -> Result<Self, Error> {
        let Duration { amount, unit } = duration;
        let Civil { year, month, .. } = self.civil();
        match unit {
            Unit::Millisecond => self.add_millis(amount),
            Unit::Second => self.add_millis(amount * as_float(SECOND)),
            Unit::Minute => self.add_millis(amount * as_float(MINUTE)),
            Unit::Hour => self.add_millis(amount * as_float(HOUR)),
            Unit::Day => self.add_days(whole(amount.round())),
            Unit::Week => self.add_days(whole((7.0 * amount).round())),
            Unit::Month => self.add_months(whole_added(month - 1, amount)),
            Unit::Year => self.add_months(whole_added(year, amount).saturating_mul(12)),
        }
    }

    fn add_millis(self, millis: f64) -> Result<Self, Error> {
        Self::from_millis(whole(as_float(self.0) + millis)).ok_or_else(out_of_range)
    }

    fn add_months(self, months: i64) -> Result<Self, Error> {
        let civil = self.civil();
        let first = Self::from_civil(Civil { month: civil.month.saturating_add(months), day: 1, ..civil }).ok_or_else(out_of_range)?;
        let Civil { year, month, .. } = first.civil();
        first.add_days(civil.day.min(days_in_month(year, month)) - 1)
    }
}

#[cfg(test)]
impl Unit {
    /// How long it lasts; about, for a month, 30 days, and a year, 365.
    pub(crate) const fn millis(self) -> i64 {
        match self {
            Self::Millisecond => 1,
            Self::Second => SECOND,
            Self::Minute => MINUTE,
            Self::Hour => HOUR,
            Self::Day => DAY,
            Self::Week => 7 * DAY,
            Self::Month => 30 * DAY,
            Self::Year => 365 * DAY,
        }
    }
}

/// The first multiple of `step` at `value` or past it.
#[cfg(test)]
pub(crate) const fn ceil_multiple(value: i64, step: i64) -> i64 {
    value.div_euclid(step) * step + if value.rem_euclid(step) == 0 { 0 } else { step }
}

impl Duration {
    /// A duration as mermaid's `parseDuration` reads it: a decimal number then `ms`, `s`, `m`, `h`, `d`, `w`, `M` or `y`.
    pub(crate) fn parse(text: &str) -> Option<Self> {
        let text = text.trim();
        let (amount, unit) = text.split_at(until(text, |c| !c.is_ascii_digit() && c != '.'));
        let (whole, fraction) = amount.split_once('.').map_or((amount, None), |(whole, fraction)| (whole, Some(fraction)));
        if !all_digits(whole) || !fraction.is_none_or(all_digits) {
            return None;
        }
        let unit = match unit {
            "ms" => Unit::Millisecond,
            "s" => Unit::Second,
            "m" => Unit::Minute,
            "h" => Unit::Hour,
            "d" => Unit::Day,
            "w" => Unit::Week,
            "M" => Unit::Month,
            "y" => Unit::Year,
            _ => return None,
        };
        Some(Self { amount: amount.parse().ok()?, unit })
    }
}

/// The English name of the month, counted from 1, as dayjs and d3 write it.
pub(crate) fn month_name(month: i64) -> &'static str {
    MONTHS[usize::try_from(month - 1).unwrap_or_default()]
}

fn out_of_range() -> Error {
    Error::Invalid { reason: format!("a gantt date falls outside the years {FIRST_YEAR} to {LAST_YEAR}") }
}

/// The first `width` characters of `text` as a number when all are ASCII digits, and the text after them.
fn number(text: &str, width: usize) -> Option<(i64, &str)> {
    let digits = text.get(..width).filter(|digits| all_digits(digits))?;
    Some((digits.parse().ok()?, &text[width..]))
}

fn all_digits(text: &str) -> bool {
    !text.is_empty() && text.bytes().all(|byte| byte.is_ascii_digit())
}

/// `date` at the time `text` names as `HH:mm`, then `:ss` and a fraction of a second.
fn with_iso_clock(date: Civil, text: &str) -> Option<Civil> {
    let (hour, rest) = number(text, 2)?;
    let (minute, rest) = number(rest.strip_prefix(':')?, 2)?;
    let (second, rest) = match rest.strip_prefix(':') {
        Some(rest) => number(rest, 2)?,
        None => (0, rest),
    };
    let milli = match rest.strip_prefix('.') {
        Some(fraction) if all_digits(fraction) => {
            fraction.bytes().chain(*b"00").take(3).fold(0, |milli, digit| milli * 10 + i64::from(digit - b'0'))
        }
        None if rest.is_empty() => 0,
        _ => return None,
    };
    Some(Civil { hour, minute, second, milli, ..date })
}

/// The whole units `amount` adds to `current`, cut as `setMonth` and `setFullYear` cut `current + amount`.
fn whole_added(current: i64, amount: f64) -> i64 {
    whole(as_float(current) + amount).saturating_sub(current)
}

#[expect(clippy::cast_precision_loss, reason = "every value here is within 2^53, so exact")]
fn as_float(value: i64) -> f64 {
    value as f64
}

/// `value` cut to an integer, as `setMonth` and `new Date(…)` cut it; past `i64`, saturated.
#[expect(clippy::cast_possible_truncation, reason = "the cast cuts toward zero and saturates, as wanted")]
fn whole(value: f64) -> i64 {
    value as i64
}

/// Days from 1970-01-01 to `year`-`month`-`day`, the month in 1..=12 (Howard Hinnant's algorithm).
const fn days_from_civil(year: i64, month: i64, day: i64) -> i64 {
    let year = if month <= 2 { year - 1 } else { year };
    let era = year.div_euclid(400);
    let year_of_era = year - era * 400;
    let day_of_year = (153 * ((month + 9) % 12) + 2) / 5 + day - 1;
    era * 146_097 + year_of_era * 365 + year_of_era / 4 - year_of_era / 100 + day_of_year - 719_468
}

const fn days_in_month(year: i64, month: i64) -> i64 {
    let next = if month == 12 { days_from_civil(year + 1, 1, 1) } else { days_from_civil(year, month + 1, 1) };
    next - days_from_civil(year, month, 1)
}

fn civil_from_days(days: i64) -> (i64, i64, i64) {
    let days = days + 719_468;
    let era = days.div_euclid(146_097);
    let day_of_era = days - era * 146_097;
    let year_of_era = (day_of_era - day_of_era / 1460 + day_of_era / 36_524 - day_of_era / 146_096) / 365;
    let day_of_year = day_of_era - (365 * year_of_era + year_of_era / 4 - year_of_era / 100);
    let shifted_month = (5 * day_of_year + 2) / 153;
    let day = day_of_year - (153 * shifted_month + 2) / 5 + 1;
    let month = if shifted_month < 10 { shifted_month + 3 } else { shifted_month - 9 };
    (year_of_era + era * 400 + i64::from(month <= 2), month, day)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(iso: &str) -> Time {
        Time::from_iso(iso).unwrap()
    }

    fn plus(iso: &str, duration: &str) -> i64 {
        at(iso).add(Duration::parse(duration).unwrap()).unwrap().millis()
    }

    #[test]
    fn a_moment_ceils_to_the_first_start_of_its_unit_at_it_or_after() {
        let moment = at("2014-01-01T10:30");

        assert_eq!(moment.ceil(Unit::Hour, 0), Some(at("2014-01-01T11:00")));
        assert_eq!(moment.ceil(Unit::Week, 1), Some(at("2014-01-06")));
        assert_eq!(moment.ceil(Unit::Month, 0), Some(at("2014-02-01")));
        assert_eq!(at("2014-01-01").ceil(Unit::Year, 0), Some(at("2014-01-01")));
    }

    #[test]
    fn a_moment_some_units_later_keeps_its_day_of_the_month() {
        assert_eq!(at("2014-01-31").later(Unit::Month, 1), Some(at("2014-02-28")));
        assert_eq!(at("2014-01-01").later(Unit::Week, 2), Some(at("2014-01-15")));
    }

    #[test]
    fn a_civil_date_turns_into_days_and_back() {
        for (year, month, day) in [(1970, 1, 1), (2000, 2, 29), (1969, 12, 31), (0, 3, 1), (-10_000, 1, 1), (10_000, 12, 31)] {
            assert_eq!(civil_from_days(days_from_civil(year, month, day)), (year, month, day));
        }
        assert_eq!(days_from_civil(2014, 1, 6), 16_076);
    }

    #[test]
    fn a_time_holds_the_years_minus_10000_to_10000_and_no_more() {
        assert_eq!(Time::from_millis(LATEST_MILLIS).map(|time| time.civil().year), Some(10_000));
        assert_eq!(Time::from_millis(EARLIEST_MILLIS).map(|time| time.civil().year), Some(-10_000));
        assert_eq!(Time::from_millis(LATEST_MILLIS + 1), None);
        assert_eq!(Time::from_millis(EARLIEST_MILLIS - 1), None);
    }

    #[test]
    fn civil_fields_past_their_range_carry_into_the_next_as_new_date_does() {
        let civil = Civil { year: 2014, month: 2, day: 30, hour: 25, minute: 0, second: 0, milli: 0 };
        assert_eq!(Time::from_civil(civil), Some(at("2014-03-03T01:00")));
        assert_eq!(Time::from_civil(Civil { month: 13, day: 0, hour: 0, ..civil }), Some(at("2014-12-31")));
        assert_eq!(Time::from_civil(Civil { day: i64::MAX, ..civil }), None);
    }

    #[test]
    fn an_iso_date_reads_as_new_date_reads_it() {
        assert_eq!(at("2014-01-06").millis(), 1_388_966_400_000);
        assert_eq!(at("2014-01-06T10:30").millis(), 1_389_004_200_000);
        assert_eq!(at("2014-01-06T10:00:00.5").millis(), 1_389_002_400_500);
        assert_eq!(at("2014-01-06T10:00:00.123456").millis(), 1_389_002_400_123);
        assert_eq!(at("2014-02-30").millis(), 1_393_718_400_000);
        assert_eq!(at("1982").millis(), 378_691_200_000);
        assert_eq!(at("1982-03T10:00").millis(), 383_824_800_000);
    }

    #[test]
    fn a_string_new_date_reads_but_not_as_iso_is_not_read() {
        for text in [
            "2014-1-6",
            "1982-3",
            "1982-",
            "2014-13-01",
            "2014-02-32",
            "2014-01-00",
            "2014-01-06T10",
            "2014-01-06T10:60",
            "2014-01-06T10:00:00.",
            "2014-01-06 ",
        ] {
            assert_eq!(Time::from_iso(text), None, "{text}");
        }
    }

    #[test]
    fn the_weekday_and_day_of_year_count_from_sunday_and_january_1st() {
        assert_eq!(at("2014-01-06").weekday(), 1);
        assert_eq!(at("1970-01-01").weekday(), 4);
        assert_eq!(at("1969-12-28").weekday(), 0);
        assert_eq!(at("2016-12-31").day_of_year(), 366);
        assert_eq!((at("2014-01-06").weekday_name(), month_name(9)), ("Monday", "September"));
    }

    #[test]
    fn a_month_added_lands_on_the_last_day_of_a_shorter_month_as_dayjs() {
        assert_eq!(plus("2014-01-31", "1M"), 1_393_545_600_000);
        assert_eq!(plus("2016-01-31", "1M"), 1_456_704_000_000);
        assert_eq!(plus("2014-01-31", "1.9M"), 1_393_545_600_000);
        assert_eq!(plus("2014-11-30", "3M"), 1_425_081_600_000);
        assert_eq!(plus("2016-02-29", "1y"), 1_488_240_000_000);
        assert_eq!(plus("2016-02-29", "1.5y"), 1_488_240_000_000);
    }

    #[test]
    fn days_and_weeks_added_round_to_whole_days_as_dayjs() {
        assert_eq!(plus("2014-01-06", "0.5d"), 1_389_052_800_000);
        assert_eq!(plus("2014-01-06", "2.5d"), 1_389_225_600_000);
        assert_eq!(plus("2014-01-06", "0.49d"), 1_388_966_400_000);
        assert_eq!(plus("2014-01-06", "1.5w"), 1_389_916_800_000);
        assert_eq!(plus("2014-01-06T10:00", "1d"), 1_389_088_800_000);
    }

    #[test]
    fn hours_minutes_seconds_and_milliseconds_added_cut_to_the_millisecond_as_dayjs() {
        assert_eq!(plus("2014-01-06", "1.5h"), 1_388_971_800_000);
        assert_eq!(plus("2014-01-06", "0.1h"), 1_388_966_760_000);
        assert_eq!(plus("2014-01-06", "30m"), 1_388_968_200_000);
        assert_eq!(plus("2014-01-06", "1.0005s"), 1_388_966_401_000);
        assert_eq!(plus("2014-01-06", "2.5ms"), 1_388_966_400_002);
    }

    #[test]
    fn a_duration_reaching_past_the_year_10000_is_refused() {
        assert_eq!(at("9999-12-31").add(Duration::parse("1y").unwrap()).map(|time| time.civil().year), Ok(10_000));
        for duration in ["2y", "100000d", "1000000000000000000000000y", "99999999999999999999h", "9999999999999M"] {
            assert_eq!(at("9999-12-31").add(Duration::parse(duration).unwrap()), Err(out_of_range()), "{duration}");
        }
    }

    #[test]
    fn a_duration_reads_as_parse_duration_reads_it() {
        assert_eq!(Duration::parse(" 3d "), Some(Duration { amount: 3.0, unit: Unit::Day }));
        assert_eq!(Duration::parse("2.5ms"), Some(Duration { amount: 2.5, unit: Unit::Millisecond }));
        assert_eq!(Duration::parse("007M"), Some(Duration { amount: 7.0, unit: Unit::Month }));
        for text in ["3", "d", "3D", "3days", ".5d", "5.d", "1.2.3d", "-1d", "3 d", "1e3d"] {
            assert_eq!(Duration::parse(text), None, "{text}");
        }
    }
}
