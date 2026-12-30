//! What a journey draws: its title, then its tasks by section, each with its score and its actors, texts decoded.

use super::marks::Marks;
use super::parse::{self, Journey, Limits};
use crate::error::Error;
use crate::source::{Prepared, entity};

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

/// A score as it is drawn: its marks, none when it is no number, then its text as the source writes it, none when the
/// marks say it whole. A score left out has neither.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Score {
    pub(super) marks: Option<Marks>,
    pub(super) text: Option<String>,
}

impl Diagram {
    pub(super) fn read(prepared: &Prepared) -> Result<Self, Error> {
        let journey = parse::read(prepared, Limits::DRAWN)?;
        let title = prepared.drawn_title(journey.title.as_deref());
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
    /// Mermaid reads a score left out as 0, which would draw as one written.
    fn from(score: &parse::Score) -> Self {
        let numeric = !score.written.is_empty() && !score.value.is_nan();
        let text = if Marks::say(score.value) { None } else { shown(&score.written) };
        Self { marks: numeric.then(|| Marks::of(score.value)), text }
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

    #[test]
    fn a_score_is_written_after_its_marks_only_when_they_do_not_say_it() {
        let sections = read("whole: 3\nother: 0x3\nhalf: 3.5\nbetween: 3.7\ntext: great\nleft out:: Me").sections;
        let scores: Vec<(bool, Option<&str>)> =
            sections[0].tasks.iter().map(|task| (task.score.marks.is_some(), task.score.text.as_deref())).collect();

        assert_eq!(scores, [(true, None), (true, None), (true, None), (true, Some("3.7")), (false, Some("great")), (false, None)]);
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
