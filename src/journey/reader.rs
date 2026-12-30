//! Reads a journey back from the rows of its drawing alone, for the tests: each section's name, then each task's name,
//! score and actors, from the columns they stand in.

use vt_canvas::text_width;

/// Columns a task stands in from its section's name, and a score from the name over it.
const INDENT: usize = 2;
/// The marks of a score, each with how far it reaches.
const MARKS: [(char, f64); 3] = [('●', 1.0), ('◐', 0.5), ('○', 0.0)];

/// Tasks read under one section's name, none for those over the first.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(super) struct Section {
    pub(super) name: String,
    pub(super) tasks: Vec<Task>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(super) struct Task {
    pub(super) name: String,
    /// The text after its marks, else how many steps they reach; nothing for a score left out.
    pub(super) score: String,
    pub(super) actors: String,
}

/// The sections `rows` draw, a journey's without its title; `named` when it has a section's name. Texts are read without
/// their blanks, as a line may end inside a word.
pub(super) fn read(rows: &[String], named: bool) -> Vec<Section> {
    let mut sections = vec![Section::default()];
    let mut in_name = false;
    let head = rows.first().and_then(|row| Head::read(row));
    let opening = if named { INDENT } else { 0 };
    let score_x = head.as_ref().map_or(opening + INDENT, |head| head.score_x);
    for (index, row) in rows.iter().enumerate() {
        let parts = parts(row);
        let Some(&(start, _)) = parts.first() else {
            sections.push(Section::default());
            continue;
        };
        let section = sections.last_mut().unwrap();
        match &head {
            Some(head) if index == 0 => section.name = head.before.clone(),
            _ if named && start == 0 => section.name += &unspaced(row),
            Some(_) => {
                let (name, rest): (Vec<_>, Vec<_>) = parts.into_iter().partition(|&(start, _)| start < score_x);
                if start == opening {
                    section.tasks.push(Task::default());
                }
                section.tasks.last_mut().unwrap().add(&name, &rest, score_x);
            }
            None if start == opening => {
                if !in_name {
                    section.tasks.push(Task::default());
                }
                section.tasks.last_mut().unwrap().add(&parts, &[], score_x);
            }
            None => section.tasks.last_mut().unwrap().add(&[], &parts, score_x),
        }
        in_name = start == opening;
    }
    sections.retain(|section| *section != Section::default());
    sections
}

impl Task {
    /// The parts of a row: those of the name, then the score, which starts on `score_x`, and the actors.
    fn add(&mut self, name: &[(usize, &str)], rest: &[(usize, &str)], score_x: usize) {
        self.name.extend(name.iter().map(|(_, part)| unspaced(part)));
        for &(start, part) in rest {
            if start == score_x { self.score += &score(part) } else { self.actors += &unspaced(part) }
        }
    }
}

/// What a score drawn as `part` is: the text after its marks, else the steps they reach.
fn score(part: &str) -> String {
    let text = part.trim_start_matches(MARKS.map(|(mark, _)| mark));
    if text.is_empty() {
        return MARKS.iter().map(|&(mark, reach)| part.matches(mark).map(|_| reach).sum::<f64>()).sum::<f64>().to_string();
    }
    unspaced(text.strip_prefix('+').filter(|_| text.len() < part.len()).unwrap_or(text))
}

/// The first row of a table: the first section's name, then where the scores stand.
struct Head {
    before: String,
    score_x: usize,
}

impl Head {
    fn read(row: &str) -> Option<Self> {
        let at = row.rfind("Score").filter(|at| matches!(row[at + "Score".len()..].trim(), "" | "Actors"))?;
        Some(Self { before: unspaced(&row[..at]), score_x: text_width(&row[..at]) })
    }
}

/// The parts of `row` two blanks or more apart, each with the column it starts on.
fn parts(row: &str) -> Vec<(usize, &str)> {
    let mut parts = Vec::new();
    let mut at = 0;
    while let Some(blanks) = row[at..].find(|char| char != ' ') {
        let start = at + blanks;
        let end = row[start..].find("  ").map_or(row.trim_end().len(), |length| start + length);
        parts.push((text_width(&row[..start]), row[start..end].trim_end()));
        at = end;
    }
    parts
}

pub(super) fn unspaced(text: &str) -> String {
    text.split_whitespace().collect()
}
