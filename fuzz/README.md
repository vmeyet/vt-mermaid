# Fuzzing

A cargo-fuzz crate in its own workspace, so the library's build never sees it.
`scripts/check` only checks that its `Cargo.lock` is current.

| Target | Feeds | Checks |
|---|---|---|
| `render` | Any source to `render`, at 100 columns | It never panics, and every row fits and is equally wide |
| `parse` | The flowchart parser alone | It never panics and keeps the limits |
| `parse_<kind>` | The parser of that kind alone | The same |

## Run

```sh
cargo +nightly fuzz run parse_gantt fuzz/corpus/parse_gantt corpus/gantt -- -max_total_time=300
```

- Give two folders: new inputs go to the first, and the second only seeds the run.
  Seed `parse` from `corpus/flowchart`, and `render` from the kind you changed.
- libFuzzer reports only inputs over 1200 seconds as slow: pass `-timeout=5` to find those that are slow for us.
- On stable, build a target with `cargo build --release --target <host>` and the sanitizer-coverage `RUSTFLAGS` that cargo-fuzz passes, then run the binary.
- The parsers are exported as `read_<kind>` only under `--cfg fuzzing`, which cargo-fuzz sets.

## What past runs found

Every parser ran for about 5 to 10 minutes, and `render` for 5 to 20 minutes from most kinds; timelines and git graphs never seeded `render`.
The flowchart, state, class and ER parsers ran again after the move to mermaid 12.4.1.

| Found in | Problem | Now |
|---|---|---|
| Layout, flowchart of 27 KiB | The layout used before ours took 35 s | A mended copy, `benches/inputs/fuzzed-subgraphs.mmd`, is refused within the step budget at 80 columns |
| `render`, ER | Subgraphs with the same name held each other and overflowed a frame | Fixed; `benches/inputs/fuzzed-er.mmd` keeps a slow case |
| `parse_gantt` | A name holding a sign overflowed while read as a date | Fixed |
| `render`, gantt | A walk over 3 million days for `excludes` took 0.7 s | Fixed: days that no word names are passed over at once |

So look first at what multiplies: names used twice, groups that hold each other, dates far apart, and long runs of one mark.
`benches/limits.rs` times the marks lexers look ahead from (`hostile_mark`).
