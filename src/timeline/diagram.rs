//! What a timeline draws: its title, then its periods by section, each with its events, texts decoded.

use super::parse::{self, Direction, Limits, Timeline};
use crate::Role;
use crate::error::Error;
use crate::label::Label;
use crate::markup::Markup;
use crate::source::{Prepared, entity};

/// Sections drawn before their colours start over, as many as mermaid's theme has.
const COLOURS: u8 = 12;

/// A timeline as it is drawn. Mermaid draws its texts as SVG text, which shows markup as written.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Diagram {
    pub(super) title: Option<String>,
    pub(super) direction: Direction,
    pub(super) sections: Vec<Section>,
}

/// Periods drawn together under their section's title; a timeline without sections has one, untitled.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Section {
    pub(super) title: Option<Label>,
    /// What it is drawn for, its number, none when untitled.
    pub(super) series: Option<Role>,
    pub(super) periods: Vec<Period>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Period {
    pub(super) text: String,
    pub(super) events: Vec<String>,
}

impl Diagram {
    pub(super) fn read(prepared: &Prepared) -> Result<Self, Error> {
        let timeline = parse::read(prepared, Limits::DRAWN)?;
        let title = prepared.drawn_title(timeline.title.as_deref());
        Ok(Self { title, direction: timeline.direction, sections: sections(timeline) })
    }
}

/// Each section with the periods written under it. Once there are sections, mermaid draws none of the periods written
/// before the first.
fn sections(timeline: Timeline) -> Vec<Section> {
    let periods = timeline.periods.into_iter().map(|period| (period.section, Period::from(period)));
    if timeline.sections.is_empty() {
        return vec![Section { title: None, series: None, periods: periods.map(|(_, period)| period).collect() }];
    }
    let numbered = timeline.sections.iter().enumerate();
    let mut sections: Vec<Section> = numbered
        .map(|(index, name)| Section { title: Some(line(name)), series: Some(Role::series(index, COLOURS)), periods: Vec::new() })
        .collect();
    for (section, period) in periods {
        if let Some(section) = section.and_then(|index| sections.get_mut(index)) {
            section.periods.push(period);
        }
    }
    sections
}

impl From<parse::Period> for Period {
    fn from(period: parse::Period) -> Self {
        Self { text: entity::decoded(&period.text), events: period.events.iter().map(|event| entity::decoded(event)).collect() }
    }
}

fn line(text: &str) -> Label {
    Label::single_line(&entity::decoded(text), Markup::None)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::source;

    fn read(source: &str) -> Diagram {
        Diagram::read(&source::prepare(source)).unwrap()
    }

    fn periods(section: &Section) -> Vec<&str> {
        section.periods.iter().map(|period| period.text.trim()).collect()
    }

    #[test]
    fn periods_written_before_the_first_section_are_not_drawn() {
        let diagram = read("timeline\n  before\n  section a\n  in a\n  section b\n");

        assert_eq!(diagram.sections.iter().map(periods).collect::<Vec<_>>(), [vec!["in a"], vec![]]);
    }

    #[test]
    fn sections_are_numbered_and_start_over_after_the_colours_of_mermaid_s_theme() {
        let titled = read(&format!("timeline\n{}", "  section a\n  b\n".repeat(13)));

        let numbers: Vec<Option<Role>> = titled.sections.iter().map(|section| section.series).collect();
        assert_eq!((numbers[0], numbers[11], numbers[12]), (Some(Role::Series(0)), Some(Role::Series(11)), Some(Role::Series(0))));
        assert_eq!(read("timeline\n  2002 : a").sections[0].series, None);
    }

    #[test]
    fn texts_show_the_characters_their_entities_name_and_markup_as_written() {
        let diagram = read("timeline\n  title a #amp; b\n  <b>2002</b> : #quot;quoted#quot;\n");

        assert_eq!(diagram.title, Some("a & b".to_owned()));
        assert_eq!(diagram.sections[0].periods[0], Period { text: "<b>2002</b> ".to_owned(), events: vec!["\"quoted\"".to_owned()] });
    }
}
