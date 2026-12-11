//! Any source, valid Mermaid or not: the gantt parser returns an error or a gantt chart within the limits, never panics,
//! and stays within libFuzzer's timeout on any input.

#![no_main]

use libfuzzer_sys::fuzz_target;
use vt_mermaid::MAX_TASKS;

fuzz_target!(|source: &str| {
    let Ok(counts) = vt_mermaid::read_gantt(source) else { return };
    assert!(counts.tasks <= MAX_TASKS, "{counts:?}");
});
