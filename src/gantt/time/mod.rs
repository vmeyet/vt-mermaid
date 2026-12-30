//! Dates as mermaid's gantt reads, adds and writes them with dayjs and d3 run under `TZ=UTC`: milliseconds since 1970
//! and calendar arithmetic written here, with no clock and no time zone.

mod axis_format;
mod date;
mod date_format;
mod date_text;
mod excludes;

pub(super) use axis_format::label;
pub(super) use date::{DAY, Duration, Time, Unit, ceil_multiple};
pub(super) use date_format::DateFormat;
pub(super) use excludes::{Excludes, Pushed, SkippedDays, Weekend};
