//! Any source, valid Mermaid or not: the mindmap parser returns an error or topics within the limit, never panics, and
//! stays within libFuzzer's timeout on any input.

#![no_main]

use libfuzzer_sys::fuzz_target;
use vt_mermaid::MAX_TOPICS;

fuzz_target!(|source: &str| {
    let Ok(counts) = vt_mermaid::read_mindmap(source) else { return };
    assert!(counts.topics <= MAX_TOPICS, "{counts:?}");
});
