//! What the gantt grammar hands mermaid's db (`ganttDb.js`), one statement at a time.

use super::lexer::{Setting, Weekday};
use crate::gantt::time::Weekend;

/// What a statement of the grammar hands the db.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum Statement {
    /// A setting and its value as written.
    Setting(Setting, String),
    InclusiveEndDates,
    Weekday(Weekday),
    Weekend(Weekend),
    Title(String),
    Section(String),
    /// A task's name and its data, after the `:`.
    Task {
        name: String,
        data: String,
    },
}
