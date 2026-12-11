//! Any source, valid Mermaid or not: the timeline parser returns an error or a timeline within the limits, never
//! panics, and stays within libFuzzer's timeout on any input.

#![no_main]

use libfuzzer_sys::fuzz_target;
use vt_mermaid::MAX_EVENTS;

fuzz_target!(|source: &str| {
    let Ok(counts) = vt_mermaid::read_timeline(source) else { return };
    assert!(counts.events <= MAX_EVENTS, "{counts:?}");
});
