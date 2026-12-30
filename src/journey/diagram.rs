//! What a journey draws: its title, then its tasks by section, each with its score and its actors, texts decoded.

use super::parse::{self, Journey, Limits};
use crate::error::Error;
use crate::source::{Prepared, entity};

/// The most dots a score draws, the top of mermaid's scale.
const TOP_SCORE: u16 = 5;

/// A journey as it is drawn, its texts still to wrap. Mermaid draws them as SVG text, which shows markup as written.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Diagram {
    pub(super) title: Option<String>,
    pub(super) sections: Vec<Section>,
}

/// Tasks drawn together under their section's name; those written before any section have none.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Section {
    pub(super) name: Option<String>,
    pub(super) tasks: Vec<Task>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Task {
    pub(super) name: String,
    pub(super) score: Score,
    pub(super) actors: Vec<String>,
}

/// A score as it is drawn: its text as the source writes it, then its marks.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Score {
    pub(super) text: String,
    pub(super) marks: Marks,
}

/// A dot for each point of a score, then a `+` for one over [`TOP_SCORE`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct Marks {
    /// None for a text that is no number, as for a score of 0 or less.
    pub(super) dots: u16,
    pub(super) over: bool,
}

impl Diagram {
    /// The front matter's title is drawn when no statement sets one, as mermaid draws it.
    pub(super) fn read(prepared: &Prepared) -> Result<Self, Error> {
        let journey = parse::read(prepared, Limits::DRAWN)?;
        let title = journey.title.as_ref().or(prepared.title.as_ref()).and_then(|title| shown(title));
        Ok(Self { title, sections: sections(journey) })
    }
}

/// The tasks written before any section, then each section with its own; those with neither a name nor a task are left out.
fn sections(journey: Journey) -> Vec<Section> {
    let names = std::iter::once(None).chain(journey.sections.iter().map(|name| shown(name)));
    let mut sections: Vec<Section> = names.map(|name| Section { name, tasks: Vec::new() }).collect();
    for task in journey.tasks {
        sections[task.section.map_or(0, |index| index + 1)].tasks.push(Task::from(task));
    }
    sections.retain(|section| section.name.is_some() || !section.tasks.is_empty());
    sections
}

impl From<parse::Task> for Task {
    fn from(task: parse::Task) -> Self {
        Self {
            name: entity::decoded(&task.name),
            score: Score::from(&task.score),
            actors: task.actors.iter().filter_map(|actor| shown(actor)).collect(),
        }
    }
}

impl From<&parse::Score> for Score {
    /// A score left out is the 0 mermaid reads.
    fn from(score: &parse::Score) -> Self {
        Self { text: shown(&score.written).unwrap_or_else(|| "0".to_owned()), marks: Marks::of(score.value) }
    }
}

impl Marks {
    /// `value` rounded to a whole dot.
    fn of(value: f64) -> Self {
        let dots = (1..=TOP_SCORE).filter(|&dot| value >= f64::from(dot) - 0.5).fold(0, u16::max);
        Self { dots, over: value > f64::from(TOP_SCORE) }
    }
}

/// `text` decoded, none when it draws nothing.
fn shown(text: &str) -> Option<String> {
    Some(entity::decoded(text)).filter(|text| !text.trim().is_empty())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::source;

    fn read(body: &str) -> Diagram {
        Diagram::read(&source::prepare(&format!("journey\n{body}"))).unwrap()
    }

    fn marks(value: f64) -> (u16, bool) {
        let Marks { dots, over } = Marks::of(value);
        (dots, over)
    }

    #[test]
    fn a_score_has_a_dot_for_each_point_up_to_five_rounded_to_the_nearest() {
        assert_eq!([0.0, 0.4, 0.5, 3.0, 3.4, 3.5, 5.0].map(marks).map(|(dots, _)| dots), [0, 0, 1, 3, 3, 4, 5]);
    }

    #[test]
    fn a_score_off_the_scale_or_no_number_never_reads_as_one_on_it() {
        assert_eq!([5.1, f64::INFINITY].map(marks), [(5, true), (5, true)]);
        assert_eq!([-2.0, f64::NEG_INFINITY, f64::NAN].map(marks), [(0, false), (0, false), (0, false)]);
    }

    #[test]
    fn tasks_written_before_any_section_come_first_without_a_name() {
        let sections = read("before: 1\nsection a\nin a: 2\nsection b").sections;
        let named: Vec<(Option<&str>, usize)> = sections.iter().map(|section| (section.name.as_deref(), section.tasks.len())).collect();

        assert_eq!(named, [(None, 1), (Some("a"), 1), (Some("b"), 0)]);
    }

    #[test]
    fn a_blank_section_keeps_its_tasks_apart_and_is_left_out_without_any() {
        let sections = read("section a\nin a: 1\nsection  \nin none: 2\nsection  \nsection b").sections;

        assert_eq!(sections.iter().map(|section| section.name.is_some()).collect::<Vec<_>>(), [true, false, true]);
    }

    #[test]
    fn an_actor_without_a_name_is_left_out_and_one_written_twice_kept_twice() {
        assert_eq!(read("a: 5: Me,, Cat, Me,").sections[0].tasks[0].actors, ["Me", "Cat", "Me"]);
    }
}
