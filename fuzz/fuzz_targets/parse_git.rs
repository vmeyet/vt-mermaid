//! Any source, valid Mermaid or not: the git graph parser returns an error or a git graph within the limits, never
//! panics, and stays within libFuzzer's timeout on any input.

#![no_main]

use libfuzzer_sys::fuzz_target;
use vt_mermaid::{MAX_BRANCHES, MAX_COMMITS};

fuzz_target!(|source: &str| {
    let Ok(counts) = vt_mermaid::read_git(source) else { return };
    assert!(counts.commits <= MAX_COMMITS && counts.branches <= MAX_BRANCHES, "{counts:?}");
});
