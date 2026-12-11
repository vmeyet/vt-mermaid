//! Mermaid's timeline db (`timelineDb.js`): what each statement adds to the timeline, or refuses.

use super::lexer::Direction;
use super::{Invalid, Limits};
use crate::error::Error;

/// A timeline as mermaid's db holds it once the source is read.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(in crate::timeline) struct Timeline {
    pub(in crate::timeline) direction: Direction,
    /// The last `title`'s text.
    pub(in crate::timeline) title: Option<String>,
    /// In the order written, a name written twice kept twice.
    pub(in crate::timeline) sections: Vec<String>,
    /// Mermaid's tasks, in the order written.
    pub(in crate::timeline) periods: Vec<Period>,
}

impl Timeline {
    /// Its sections, periods and events together, as [`MAX_EVENTS`](crate::MAX_EVENTS) counts them.
    #[cfg(any(test, fuzzing))]
    pub(in crate::timeline) fn events(&self) -> usize {
        self.sections.len() + self.periods.iter().map(|period| 1 + period.events.len()).sum::<usize>()
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(in crate::timeline) struct Period {
    /// The index of the last section written before it; none before the first.
    pub(in crate::timeline) section: Option<usize>,
    /// As written, the spaces before its `:` kept.
    pub(in crate::timeline) text: String,
    pub(in crate::timeline) events: Vec<String>,
}

/// What a statement of the grammar hands the db.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum Statement {
    Direction(Direction),
    Title(String),
    Section(String),
    Period(String),
    /// An event of the last period written, on its line or on a line of its own.
    Event(String),
}

/// The timeline `statements` make, refused once they hold more sections, periods and events than `limits` allow.
pub(super) fn apply(statements: Vec<Statement>, limits: Limits) -> Result<Timeline, Error> {
    let mut timeline = Timeline { direction: Direction::LeftRight, title: None, sections: Vec::new(), periods: Vec::new() };
    let mut counted = 0;
    for statement in statements {
        counted += usize::from(matches!(statement, Statement::Section(_) | Statement::Period(_) | Statement::Event(_)));
        if counted > limits.events {
            return Err(Error::TooManyEvents { events: counted });
        }
        match statement {
            Statement::Direction(direction) => timeline.direction = direction,
            Statement::Title(title) => timeline.title = Some(title),
            Statement::Section(name) => timeline.sections.push(name),
            Statement::Period(text) => {
                timeline.periods.push(Period { section: timeline.sections.len().checked_sub(1), text, events: Vec::new() });
            }
            Statement::Event(event) => match timeline.periods.last_mut() {
                Some(period) => period.events.push(event),
                None => return Err(Invalid::NoPeriod { event }.into()),
            },
        }
    }
    Ok(timeline)
}

#[cfg(test)]
mod tests {
    use super::super::parse;
    use super::*;

    fn read(source: &str) -> Result<Timeline, Error> {
        parse(source, Limits::DRAWN)
    }

    #[test]
    fn an_event_on_a_line_of_its_own_goes_to_the_last_period() {
        let events = read("timeline\n  2002 : LinkedIn\n  2004 : Facebook\n       : Google\n")
            .map(|timeline| timeline.periods.into_iter().map(|period| period.events).collect::<Vec<_>>());

        assert_eq!(events, Ok(vec![vec!["LinkedIn".to_owned()], vec!["Facebook".to_owned(), "Google".to_owned()]]));
    }

    #[test]
    fn an_event_before_any_period_is_invalid() {
        let refused = read("timeline\n  section s\n  : orphan\n");

        assert_eq!(refused, Err(Error::Invalid { reason: "an event comes before any period: orphan".to_owned() }));
    }

    #[test]
    fn a_period_belongs_to_the_last_section_written_before_it() {
        let sections = read("timeline\n  before\n  section a\n  section b\n  in b\n")
            .map(|timeline| timeline.periods.iter().map(|period| period.section).collect::<Vec<_>>());

        assert_eq!(sections, Ok(vec![None, Some(1)]));
    }

    #[test]
    fn the_last_title_and_the_header_direction_count() {
        let timeline = read("timeline TD\n  title first\n  title last\n");

        assert_eq!(timeline.map(|timeline| (timeline.direction, timeline.title)), Ok((Direction::TopDown, Some("last".to_owned()))));
    }

    #[test]
    fn sections_periods_and_events_count_towards_the_limit_but_a_title_does_not() {
        let limits = Limits { events: 3, ..Limits::DRAWN };
        let source = "timeline\n  title t\n  section s\n  p : e\n";

        assert!(parse(source, limits).is_ok());
        assert_eq!(parse(&format!("{source}  : over\n"), limits), Err(Error::TooManyEvents { events: 4 }));
    }
}
