//! mermaid's `axisFormat`: a tick's label written with d3-time-format's directives, as `timeFormat` writes it.

use super::date::{Civil, Time, month_name};

/// d3's directives this module does not port: each is written as the source writes it.
const NOT_PORTED: &str = "cfgGqUuVwWxXZ";

/// `time` written as d3's `timeFormat(format)` writes it under `TZ=UTC`; a `%` before a character d3 does not know is
/// left out, as d3 leaves it.
pub(crate) fn label(format: &str, time: Time) -> String {
    let civil = time.civil();
    let mut label = String::new();
    let mut chars = format.chars();
    while let Some(c) = chars.next() {
        if c != '%' {
            label.push(c);
            continue;
        }
        let mut directive = chars.next();
        let modifier = directive.filter(|&c| "-_0".contains(c));
        if modifier.is_some() {
            directive = chars.next();
        }
        let Some(directive) = directive else { break };
        let fill = match modifier.unwrap_or(if directive == 'e' { '_' } else { '0' }) {
            '-' => "",
            '_' => " ",
            _ => "0",
        };
        match written(directive, fill, time, civil) {
            Some(written) => label.push_str(&written),
            None if NOT_PORTED.contains(directive) => label.extend(['%'].into_iter().chain(modifier).chain([directive])),
            None => label.push(directive),
        }
    }
    label
}

fn written(directive: char, fill: &str, time: Time, civil: Civil) -> Option<String> {
    Some(match directive {
        'Y' => pad(civil.year % 10_000, fill, 4),
        'y' => pad(civil.year % 100, fill, 2),
        'm' => pad(civil.month, fill, 2),
        'd' | 'e' => pad(civil.day, fill, 2),
        'H' => pad(civil.hour, fill, 2),
        'I' => pad(if civil.hour % 12 == 0 { 12 } else { civil.hour % 12 }, fill, 2),
        'M' => pad(civil.minute, fill, 2),
        'S' => pad(civil.second, fill, 2),
        'L' => pad(civil.milli, fill, 3),
        'j' => pad(time.day_of_year(), fill, 3),
        'p' => (if civil.hour < 12 { "AM" } else { "PM" }).to_owned(),
        'a' => time.weekday_name()[..3].to_owned(),
        'A' => time.weekday_name().to_owned(),
        'b' => month_name(civil.month)[..3].to_owned(),
        'B' => month_name(civil.month).to_owned(),
        's' => time.millis().div_euclid(1000).to_string(),
        'Q' => time.millis().to_string(),
        '%' => "%".to_owned(),
        _ => return None,
    })
}

/// `value` padded on the left with `fill` to `width` characters, its sign before the padding, as d3's `pad` does.
fn pad(value: i64, fill: &str, width: usize) -> String {
    let (sign, digits) = (if value < 0 { "-" } else { "" }, value.unsigned_abs().to_string());
    format!("{sign}{}{digits}", fill.repeat(width.saturating_sub(digits.len())))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(iso: &str) -> Time {
        Time::from_text(iso).unwrap()
    }

    #[test]
    fn each_directive_ported_writes_as_d3_writes_it() {
        assert_eq!(
            label("%Y %y %m %d %e %H %I %M %S %L %p %a %A %b %B %j %% %s %Q", at("2014-01-06T14:05:09.007")),
            "2014 14 01 06  6 14 02 05 09 007 PM Mon Monday Jan January 006 % 1389017109 1389017109007"
        );
        assert_eq!(label("%I%p %j %Y %y", at("0005-12-31")), "12AM 365 0005 05");
    }

    #[test]
    fn a_pad_modifier_sets_the_fill_as_d3() {
        assert_eq!(label("%-d|%_d|%0e|%e", at("2014-01-06")), "6| 6|06| 6");
    }

    #[test]
    fn a_directive_not_ported_is_written_as_the_source_writes_it() {
        assert_eq!(label("%U %-W %0c", at("2014-01-06")), "%U %-W %0c");
    }

    #[test]
    fn a_percent_before_a_character_d3_does_not_know_or_at_the_end_is_left_out() {
        assert_eq!(label("%h %d %", at("2014-01-06")), "h 06 ");
        assert_eq!(label("%Hh%M", at("2014-01-06T09:30")), "09h30");
    }
}
