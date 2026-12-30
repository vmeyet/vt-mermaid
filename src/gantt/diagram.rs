//! What a gantt chart draws: its title, its rows in order, a section's title before its first task, its `vert` markers
//! and how its axis is labelled, texts decoded.

use super::axis::{Axis, Interval, Span};
use super::parse::{self, Gantt, Limits};
use super::time::Time;
use crate::Role;
use crate::error::Error;
use crate::label::Label;
use crate::source::{Prepared, entity};

/// The axis format mermaid takes when the source sets none, and under `dateFormat D`.
const AXIS_FORMAT: &str = "%Y-%m-%d";
const DAY_AXIS_FORMAT: &str = "%d";

/// A gantt chart as it is drawn, its rows' texts still to wrap. Mermaid draws its texts as SVG text, which shows markup
/// as written.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Diagram {
    pub(super) title: Option<Label>,
    pub(super) rows: Vec<Row>,
    pub(super) verts: Vec<Vert>,
    pub(super) axis: Axis,
    /// None without tasks.
    pub(super) span: Option<Span>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum Row {
    /// A section's title, before its first task.
    Section(String),
    Task(Task),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Task {
    pub(super) name: String,
    pub(super) in_section: bool,
    pub(super) start: Time,
    /// Its end drawn, before the excluded days at its end.
    pub(super) end: Time,
    pub(super) role: Role,
    pub(super) milestone: bool,
}

/// A line across the rows at a moment, its name under the axis.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Vert {
    pub(super) name: Label,
    pub(super) at: Time,
}

impl Diagram {
    /// The front matter's title is drawn when no statement sets one, as mermaid draws it.
    pub(super) fn read(prepared: &Prepared) -> Result<Self, Error> {
        let gantt = parse::read(prepared, Limits::DRAWN)?;
        Ok(Self::from(Gantt { title: gantt.title.or_else(|| prepared.title.clone()), ..gantt }))
    }
}

impl From<Gantt> for Diagram {
    fn from(gantt: Gantt) -> Self {
        let span = gantt.tasks.iter().map(|task| task.start).min().zip(gantt.tasks.iter().map(|task| task.end).max());
        Self {
            title: gantt.title.as_deref().map(line),
            rows: rows(&gantt),
            verts: gantt.tasks.iter().filter(|task| task.tags.vert).map(|task| Vert { name: line(&task.name), at: task.start }).collect(),
            axis: Axis {
                format: axis_format(&gantt),
                interval: gantt.tick_interval.as_deref().and_then(Interval::read),
                weekday: gantt.weekday,
            },
            span: span.map(|(start, end)| Span { start, end }),
        }
    }
}

/// Each task but `vert` markers in order, its section's title before it when it opens one.
fn rows(gantt: &Gantt) -> Vec<Row> {
    let mut rows = Vec::new();
    let mut section = None;
    for task in gantt.tasks.iter().filter(|task| !task.tags.vert) {
        if task.section != section
            && let Some(title) = task.section.and_then(|index| gantt.sections.get(index))
        {
            rows.push(Row::Section(entity::decoded(title)));
        }
        section = task.section;
        rows.push(Row::Task(Task::from(task)));
    }
    rows
}

impl From<&parse::Task> for Task {
    fn from(task: &parse::Task) -> Self {
        let tags = task.tags;
        let role = if tags.crit {
            Role::Critical
        } else if tags.done {
            Role::Done
        } else if tags.active {
            Role::Active
        } else {
            Role::Node
        };
        Self {
            name: entity::decoded(&task.name),
            in_section: task.section.is_some(),
            start: task.start,
            end: task.drawn_end.unwrap_or(task.end),
            role,
            milestone: tags.milestone,
        }
    }
}

/// The `axisFormat` set, else mermaid's default for the `dateFormat`.
fn axis_format(gantt: &Gantt) -> String {
    let default = if gantt.date_format == "D" { DAY_AXIS_FORMAT } else { AXIS_FORMAT };
    gantt.axis_format.clone().unwrap_or_else(|| default.to_owned())
}

fn line(text: &str) -> Label {
    Label::whole_line(entity::decoded(text).trim())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::source;

    fn read(source: &str) -> Diagram {
        Diagram::read(&source::prepare(source)).unwrap()
    }

    fn tasks(diagram: &Diagram) -> Vec<&Task> {
        diagram.rows.iter().filter_map(|row| if let Row::Task(task) = row { Some(task) } else { None }).collect()
    }

    #[test]
    fn a_section_title_comes_before_its_first_task_and_tasks_before_any_section_have_none() {
        let diagram = read("gantt\n  a : 2014-01-01, 1d\n  section S\n  b : 1d\n  c : 1d\n  section T\n  section U<br>V\n  d : 1d");

        let text = |row: &Row| match row {
            Row::Section(text) | Row::Task(Task { name: text, .. }) => text.trim().to_owned(),
        };
        assert_eq!(diagram.rows.iter().map(text).collect::<Vec<_>>(), ["a", "S", "b", "c", "U<br>V", "d"]);
    }

    #[test]
    fn critical_wins_over_done_which_wins_over_active() {
        let diagram = read("gantt\n  a : crit, done, 2014-01-01, 1d\n  b : active, done, 1d\n  c : active, 1d\n  d : 1d");

        let roles: Vec<Role> = tasks(&diagram).iter().map(|task| task.role).collect();
        assert_eq!(roles, [Role::Critical, Role::Done, Role::Active, Role::Node]);
    }

    #[test]
    fn the_front_matter_s_title_is_drawn_unless_a_statement_sets_one() {
        let title = |statement: &str| {
            read(&format!("---\ntitle: Matter\n---\ngantt\n{statement}  a : 2014-01-01, 1d")).title.map(|title| title.lines)
        };

        assert_eq!(title(""), Some(vec!["Matter".to_owned()]));
        assert_eq!(title("  title Chart\n"), Some(vec!["Chart".to_owned()]));
    }

    #[test]
    fn a_vert_marker_takes_no_row_and_counts_in_the_span() {
        let diagram = read("gantt\n  a : 2014-01-02, 1d\n  m : vert, 2014-01-01, 0d");

        assert_eq!(tasks(&diagram).len(), 1);
        assert_eq!(diagram.verts[0].name.lines, ["m"]);
        assert_eq!(diagram.span.map(|span| span.start), Time::from_text("2014-01-01"));
    }

    #[test]
    fn a_bar_ends_before_the_excluded_days_at_its_end() {
        let diagram = read("gantt\n  excludes weekends\n  a : 2014-01-02, 2d");

        assert_eq!(tasks(&diagram)[0].end, Time::from_text("2014-01-04").unwrap());
    }

    #[test]
    fn the_axis_reads_days_alone_under_date_format_d_unless_an_axis_format_is_set() {
        assert_eq!(read("gantt\n  dateFormat D\n  a : 1, 1d").axis.format, "%d");
        assert_eq!(read("gantt\n  dateFormat D\n  axisFormat %m\n  a : 1, 1d").axis.format, "%m");
        assert_eq!(read("gantt\n  a : 2014-01-01, 1d").axis.format, "%Y-%m-%d");
    }
}
