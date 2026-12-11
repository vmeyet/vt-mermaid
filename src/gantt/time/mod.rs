//! Dates as mermaid's gantt reads, adds and writes them with dayjs and d3 run under `TZ=UTC`: milliseconds since 1970
//! and calendar arithmetic written here, with no clock and no time zone.

mod axis_format;
mod date;
mod date_format;
mod excludes;

pub(super) use excludes::Weekend;
