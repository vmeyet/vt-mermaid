//! Mermaid's journey db (`journeyDb.js`): what each statement adds to the journey.

use super::Limits;
use super::score::Score;
use crate::error::Error;
use crate::source::is_space;

/// A journey as mermaid's db holds it once the source is read.
#[derive(Debug, Clone, Default, PartialEq)]
pub(in crate::journey) struct Journey {
    /// The last `title`'s text.
    pub(in crate::journey) title: Option<String>,
    /// In the order written, a name written twice kept twice.
    pub(in crate::journey) sections: Vec<String>,
    /// In the order written.
    pub(in crate::journey) tasks: Vec<Task>,
}

#[derive(Debug, Clone, PartialEq)]
pub(in crate::journey) struct Task {
    /// The index of the last section written before it; none before the first.
    pub(in crate::journey) section: Option<usize>,
    /// As written, the spaces before its `:` kept.
    pub(in crate::journey) name: String,
    pub(in crate::journey) score: Score,
    /// Each without the spaces around it, empty where nothing is written between two commas.
    pub(in crate::journey) actors: Vec<String>,
}

/// What a statement of the grammar hands the db.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum Statement {
    Title(String),
    Section(String),
    /// A task's name and what follows its first `:`.
    Task {
        name: String,
        data: String,
    },
}

/// The journey `statements` make, refused once it holds more tasks than `limits` allow.
pub(super) fn apply(statements: Vec<Statement>, limits: Limits) -> Result<Journey, Error> {
    let mut journey = Journey::default();
    for statement in statements {
        match statement {
            Statement::Title(title) => journey.title = Some(title),
            Statement::Section(name) => journey.sections.push(name),
            Statement::Task { name, data } => {
                if journey.tasks.len() == limits.tasks {
                    return Err(Error::TooManyTasks { tasks: limits.tasks + 1 });
                }
                journey.tasks.push(task(journey.sections.len().checked_sub(1), name, &data));
            }
        }
    }
    Ok(journey)
}

/// `addTask`: a score, then actors between commas after a `:`; what follows another `:` is left out.
fn task(section: Option<usize>, name: String, data: &str) -> Task {
    let mut pieces = data.split(':');
    let score = Score::read(pieces.next().unwrap_or_default());
    let actors = pieces.next().map(|actors| actors.split(',').map(|actor| actor.trim_matches(is_space).to_owned()).collect());
    Task { section, name, score, actors: actors.unwrap_or_default() }
}

#[cfg(test)]
mod tests {
    use super::super::parse;
    use super::*;

    fn read(body: &str) -> Journey {
        parse(&format!("journey\n{body}\n"), Limits::DRAWN).unwrap()
    }

    fn actors(task: &str) -> Vec<String> {
        read(task).tasks.remove(0).actors
    }

    #[test]
    fn a_task_belongs_to_the_last_section_written_before_it() {
        let journey = read("before: 1\nsection a\nsection b\nin b: 2");

        assert_eq!(journey.sections, ["a", "b"]);
        assert_eq!(journey.tasks.iter().map(|task| task.section).collect::<Vec<_>>(), [None, Some(1)]);
    }

    #[test]
    fn a_task_has_a_name_a_score_and_its_actors() {
        let journey = read("Make tea : 5: Me, the Cat");

        assert_eq!((journey.tasks[0].name.as_str(), journey.tasks[0].score.value), ("Make tea ", 5.0));
        assert_eq!(journey.tasks[0].actors, ["Me", "the Cat"]);
    }

    #[test]
    fn a_task_without_actors_has_none_and_one_ending_in_a_colon_and_spaces_an_empty_one() {
        assert_eq!(actors("a: 5"), [""; 0]);
        assert_eq!(actors("a: 5: "), [""]);
        assert_eq!(actors("a: 5: Me,, Cat,"), ["Me", "", "Cat", ""]);
    }

    #[test]
    fn what_follows_a_third_colon_is_left_out() {
        assert_eq!(actors("a: 5: Me: Cat"), ["Me"]);
    }

    #[test]
    fn an_actor_alone_after_the_name_is_read_as_the_score() {
        let journey = read("a: Me");

        assert!(journey.tasks[0].score.value.is_nan());
        assert_eq!((journey.tasks[0].score.written.as_str(), journey.tasks[0].actors.len()), ("Me", 0));
    }

    #[test]
    fn the_last_title_counts() {
        assert_eq!(read("title first\ntitle last").title, Some("last".to_owned()));
    }

    #[test]
    fn tasks_count_towards_the_limit_but_titles_and_sections_do_not() {
        let limits = Limits { tasks: 1, ..Limits::DRAWN };
        let source = "journey\ntitle t\nsection s\na: 5\nsection u\n";

        assert!(parse(source, limits).is_ok());
        assert_eq!(parse(&format!("{source}b: 5\n"), limits), Err(Error::TooManyTasks { tasks: 2 }));
    }
}
