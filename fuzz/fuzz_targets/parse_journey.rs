//! Any source, valid Mermaid or not: the journey parser returns an error or tasks within the limit, never panics, and
//! stays within libFuzzer's timeout on any input.

#![no_main]

use libfuzzer_sys::fuzz_target;
use vt_mermaid::MAX_TASKS;

fuzz_target!(|source: &str| {
    let Ok(counts) = vt_mermaid::read_journey(source) else { return };
    assert!(counts.tasks <= MAX_TASKS, "{counts:?}");
});
