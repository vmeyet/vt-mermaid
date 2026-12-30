//! Any source, valid Mermaid or not: the pie parser returns an error or slices within the limit, never panics, and stays
//! within libFuzzer's timeout on any input.

#![no_main]

use libfuzzer_sys::fuzz_target;
use vt_mermaid::MAX_SLICES;

fuzz_target!(|source: &str| {
    let Ok(counts) = vt_mermaid::read_pie(source) else { return };
    assert!(counts.slices <= MAX_SLICES, "{counts:?}");
});
