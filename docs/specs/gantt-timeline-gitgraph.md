# Gantt, timeline and gitGraph diagrams

## TL;DR

`render` returns `Error::Unsupported` for `gantt`, `timeline` and `gitGraph`, which are 388 corpus inputs and the next most common kinds after the seven already drawn.
Each becomes a `Kind::Own` kind with a hand-ported mermaid 12.3.0 parser and a layout of its own, drawn on plain vt-canvas.
None of them uses vt-graph or the `graph` router.
Every layout is one linear pass per placement, with no clock, no timezone and no randomness.

## Scope

In:

- Parsers for `gantt.jison`, `timeline.jison` and `gitGraph.langium`, each with its db and level A and B agreement with the oracle.
- One drawing per kind, with a fit ladder that ends in a narrow form or in `Error::TooWide`.
- Limits and typed errors, fuzz targets, benches, snapshots, scoreboard rows and `docs/comparison.md`.
- Updates to `ARCHITECTURE.md`, the `README.md` and `wasm/` (role names and limits) in the MR that changes each one.

Out (see [Before and after](#before-and-after)):

- Front-matter `config:` (`displayMode: compact`, `parallelCommits`, `showCommitLabel`, `mainBranchName`, `disableMulticolor`).
- Gantt today marker, shading of excluded days, `click` links, timezones and DST.
- Colours per section or per branch.
- The `measure` feature for these kinds.

## Decisions

| Decision | Choice | Why | Rejected |
|---|---|---|---|
| Drawing path | `Kind::Own` on plain vt-canvas for all three | Each layout is fixed by the source: dates, period order or commit order. Nothing is left to search. | `graph` layout and router: it reorders nodes and spends A* steps on lines that are straight by construction |
| vt-graph | Not used | It is unpublished, so a dependency on it blocks a crates.io release. It has no time axis and no start..end bar (`XyChart` bars start at 0). Its axis is `pub(super)`. Its `Role` would need a lossy rebuild into vt-mermaid's canvas. | Depend on it now. Add a public span bar and time axis to it first. |
| Bars | `Canvas::fill_row` in eighths (vt-canvas 0.1.1) | A bar starts and ends to an eighth of a column with no new code. ASCII gets a texture per role. | Writing `█` as text: the ASCII glyph set would not map it |
| Gantt time model | `i64` milliseconds since 1970 UTC, with civil-date arithmetic written in the crate | It is pure and needs no new crate. The oracle runs with `TZ=UTC`, so mermaid's local time equals ours. | `chrono` or `time`: a new crate and more wasm for about 150 lines of arithmetic |
| Gantt `today` | Not drawn. `after` or `until` naming no known task is `Error::Invalid` ("`after` names no task: x"). | mermaid falls back to the clock there (`ganttDb.js:345`, `:439`). A pure library cannot read the clock, and a typo should not draw a bar at a date that changes every day. | `Settings::today`: public API for an edge case |
| Gantt date strings `dateFormat` cannot read | Read as V8's `new Date(str)` reads them, ISO or free form; any other string is `Error::Invalid`. Changed since: only ISO was read at first, as porting the free form looked out of proportion. | One mistyped date (`2019-09-1`) should not refuse a whole chart mermaid draws. | ISO alone |
| Gantt task state | New roles `Role::Done`, `Role::Active` and `Role::Critical` on bars. A critical task's name is bold. | mermaid tells states apart by colour only, and roles are how this crate carries colour. ASCII textures differ per role, and bold keeps `crit` visible without colour. | Marker glyphs in the gutter |
| Gantt task names | In a left gutter, never inside the bar | Text on a one-row `█` bar cannot be read. | mermaid's inside or outside placement, which needs font metrics |
| Gantt ticks | d3-time's interval table, picking the finest interval whose labels fit 2 columns apart. `tickInterval` is used if it fits, else the next coarser interval. | d3 aims for about 10 ticks on SVG. A terminal is bound by label width. | Porting d3's tick count |
| Timeline `TD` | Draws the vertical form | mermaid parses `TD` but ignores it. The intent is clear and the vertical form already exists as the narrow fallback. | Ignore it as mermaid does |
| gitGraph links | One rule for every link: along the parent's lane up to the column before the child, then across to the child's lane | That column never holds a commit, so no line ever runs over a commit and no search is needed. | mermaid's arcs and `findLane` rerouting |
| gitGraph ids mermaid generates | Not drawn | mermaid writes `<seq>-<7 random hex>` (`gitGraphAst.ts:66`, `:118`). A pure port cannot reproduce it and the text carries no meaning. | Drawing `<seq>` |
| gitGraph orientation | As the header says (`LR` by default). An `LR` drawing too wide falls back to `TB`, one commit per row like `git log --graph`. | `TB` fits any width that holds the lanes. | Folding LR into several bands |
| Limits | New `MAX_TASKS` 1000, `MAX_EVENTS` 1000, `MAX_COMMITS` 1000 and `MAX_BRANCHES` 50, each with an `Error::TooMany…` variant that `is_limit` covers | Each is one row or column per item, as messages are, so 1000 matches `MAX_MESSAGES`. 50 lanes match `MAX_PARTICIPANTS`. One concept gets one word. | Reusing `MAX_NODES`: tasks, events and commits are not nodes, and the error would name the wrong thing |
| Gantt excluded days | Walk day by day as `fixTaskDates` does, each day one step of `max_steps`, and stop at mermaid's 10000-day throw | It is faithful, the existing budget bounds it (`TooComplex`), and an all-days-excluded week cannot loop. | Closed-form counting: it diverges from mermaid's edge cases |
| Markup in labels | Drawn as written in all three kinds (assumed) | All three render SVG text, which shows tags as written. The first draw MR checks this on mermaid's SVG and fills the emphasis table. | — |
| Kind order | Timeline, then gitGraph, then gantt | Simplest first: timeline proves the `Own` and scoreboard plumbing, and gantt carries the date work. | Gantt first |

## Design

```mermaid
flowchart TD
  S[source] --> P[source::prepare] --> K{kind::HEADERS}
  K -->|timeline| T[timeline::parse] --> TD[timeline::diagram]
  K -->|gitGraph| G[git::parse] --> GD[git::diagram]
  K -->|gantt| N[gantt::parse + gantt::time] --> ND[gantt::diagram]
  T & G & N -->|syntax or db error| EI[Error::Invalid]
  T & G & N -->|over a limit| EL[Error::TooMany…]
  N -->|day walk over max_steps| EC[Error::TooComplex]
  TD & GD & ND --> L[fit ladder: place, draw]
  L -->|fits| C[Canvas of Paint cells]
  L -->|last rung too wide| EW[Error::TooWide]
  L -->|over MAX_CELLS| ET[Error::TooLarge]
```

Each kind has the shape `sequence` has: `parse/{lexer, grammar, db, agreement}`, `diagram`, `layout`, `draw`.
`render_with` tries a const list of `Fit` values in order, as `sequence::render_with` does.

| Piece | New / Reused | Where |
|---|---|---|
| Kind dispatch | Reused | `src/kind.rs` `HEADERS`: `not_drawn` becomes `drawn(…, Kind::Own(<kind>::render_with))` |
| Preparation, entities, comments | Reused | `src/source/` |
| Text wrap, `<br>`, cut with `⋯` | Reused | `src/label.rs` `Label`, `Wrap` |
| Diagram title over the drawing | Moved, then reused | `graph::draw::Title` moves to `src/title.rs` (MR 0) and is used by `graph` and the three new kinds |
| Langium token loop | Copied in shape | `src/architecture/parse/lexer.rs`; gitGraph gets its own `lexer.rs` with the same `tokens` and `Kind` layout |
| Oracle meanings | Extended | `oracle/oracle.mjs` `MEANINGS`: `timelineMeaning`, `gitMeaning` (with `stableIds`), `ganttMeaning`; `npm run` sets `TZ=UTC` |
| Calendar arithmetic, dayjs parse, d3 format | New | `src/gantt/time/{date,parse,format}.rs`. It stays private to `gantt` until a second kind needs it (xychart is planned for vt-graph). |
| Time axis | New | `src/gantt/axis.rs`: the tick table, tick choice and the axis rows |
| Lane layout | New | `src/git/layout.rs`: one layout on a main axis and a cross axis, transposed for `TB` and mirrored for `BT` |
| Roles | New | `src/role.rs` `Done`, `Active`, `Critical`; `Paint::texture` returns the role's texture; `wasm/src/lib.rs` names them; `claude-plugin/hooks/register.tsx` maps them to theme keys |
| Limits | New | `src/error.rs`, `src/lib.rs` re-exports, `wasm/` limit kinds |

### Gantt

Supported first: every statement in `gantt.jison` (`dateFormat`, `axisFormat`, `tickInterval`, `excludes`, `includes`, `weekday`, `weekend`, `todayMarker`, `inclusiveEndDates`, `topAxis`, `title`, `section`, tasks, `click`, `acc*`).
Task tags `done`, `active`, `crit`, `milestone` and `vert` are read in any order, `after` and `until` with several ids, durations `ms s m h d w M y` with decimals, and `getTasks`' 11 passes for forward references.

Refused with `Error::Invalid`, each a listed level A divergence:

- `after` or `until` naming no known task (mermaid uses today).
- A date string neither `dateFormat` nor `new Date` reads.
- A `dateFormat` token outside `YYYY YY M MM MMM MMMM D DD Do H HH h hh m mm s ss S SS SSS A a X x [text]`. `Z`, `Q` and `w` are not read, and the corpus uses none of them.

Accepted and not drawn: `todayMarker`, `click`, `call`, `includes` shading, `weekday` (used only for week ticks, so it is read).

Drawn, at 80 columns:

```text
                                A Gantt Diagram

Section
  A task          █████████████████████████████████████
  Another task                                         █████████████████████████
Another
  Task in Another               ███████████████
  another task                                 █████████████████████████████
                  ─────┬────────┬───────┬────────┬────────┬───────┬────────┬────
                     01-05    01-12   01-19    01-26    02-02   02-09    02-16
```

- **Gutter**: a section title on its own row, its tasks indented 2. The gutter is as wide as the widest name, up to half the width or 30 columns, where names wrap.
- **Scale**: from the first start to the last `endTime` (as mermaid's domain), over the columns left, in eighths. A bar ends at `renderEndTime`, so trailing excluded days are not drawn.
- **Milestone**: `⬥` (`Symbol::FilledDiamond`) on the middle of its span.
- **`vert`**: a dashed vertical line `┆` through the task rows at its date, with its name under the axis labels.
- **Axis**: under the tasks. With `topAxis` it is drawn above them as well.
- **Roles**: bar `Node`, or `Done`, `Active` or `Critical` (critical wins when combined); names and ticks `Label`; axis line `Edge`; section titles `Group`.

Narrow fallback, at 36 columns: names go on their own row and the bar takes the full width.

```text
Section
A task
██████████████████████
Another task
                      ██████████████
Another
Task in Another
        █████████
another task
                 █████████████████
───┬─────────┬─────────┬─────────┬──
 01-05     01-19     02-02     02-16
```

The fit ladder is: gutter at full width, gutter cut to 16 columns, then stacked.
Each rung needs at least 10 columns of chart, else the result is `TooWide`.

### Timeline

Supported first: the whole `timeline.jison`, which is `title`, `section`, `period : event : event`, continuation lines `: event`, `acc*`, `LR` and `TD`.
mermaid's quirks are kept: periods before the first `section` are not drawn once sections exist, and an event before any period is `Error::Invalid` (mermaid throws a `TypeError`).

Drawn at 80 columns (`LR`): periods share the width equally, each column at most 24 wide, and events wrap to the column.

```text
                   History of Social Media Platform

Early ────────────────────────────  Later ────────────────────────────
╭──────────────╮  ╭──────────────╮  ╭──────────────╮  ╭──────────────╮
│     2002     │  │     2004     │  │     2005     │  │     2006     │
╰───────┬──────╯  ╰───────┬──────╯  ╰───────┬──────╯  ╰───────┬──────╯
────────┼─────────────────┼─────────────────┼─────────────────┼──────►
        ┆                 ┆                 ┆                 ┆
    LinkedIn          Facebook          YouTube           Twitter

                       Google
```

Narrow fallback, and the form `timeline TD` draws:

```text
History of Social Media Platform

Early   │
  2002 ─┬─ LinkedIn
        │
  2004 ─┼─ Facebook
        │  Google
Later   │
  2005 ─┼─ YouTube
        │
  2006 ─┴─ Twitter
```

- **Roles**: period box `Node`; axis and connectors `Edge`; events and periods `Label`; section titles and rules `Group`.
- **Ladder**: `LR` with events wrapped to the column, from 24 down to 10 columns. Then vertical, with the period gutter at most 20 and events wrapped to the rest. Under 20 columns the result is `TooWide`.

### gitGraph

Supported first: the whole `gitGraph.langium`, which is `commit` (`id`, `msg`, `tag` repeated, `type`), `branch … order:`, `checkout`/`switch`, `merge` (`id`, `tag`, `type`), `cherry-pick` (`id`, `parent`, `tag`), headers `LR:`, `TB:`, `BT:`, and `title`/`acc*`.
The db raises the same 13 errors in mermaid's order (`gitGraphAst.ts:140-367`), each as `Error::Invalid`.
A cherry-pick's tag defaults to `cherry-pick:<id>` as in mermaid.

Drawn at 80 columns (`LR`): a lane per branch in `order` (stable sort), one commit per column slot, and the slot as wide as the widest drawn id plus 3, up to 15.

```text
                             [v1.0]
main     ⬤────────┬──────────⬤──────────────────┬◉
         init     │          fix                │release
                  │                             │
develop           ╰⬤───────────────────⬤────────╯
                   feat                test
```

Fallback, and the form `TB:` draws (`BT:` is the same mirrored): one commit per row, 2 rows apart, and lanes 3 columns apart.
The first commit of each branch names it.

```text
⬤     init (main)
├──╮
│  ⬤  feat (develop)
│  │
⬤  │  fix [v1.0]
│  │
│  ⬤  test
├──╯
◉     release
```

- **Links**: one rule (see Decisions). A cherry-pick's link from its source is dashed. Crossing lanes draw `┼`.
- **Commit glyphs**: `NORMAL` `⬤`, `MERGE` `◉`, `HIGHLIGHT` `⬥`, `REVERSE` `╳`, and `CHERRY_PICK` `⬤`. These are vt-canvas symbols and tips with ASCII forms.
- **Roles**: commits `Node`; lanes and links `Edge`; ids and tags `Label`; branch names `Group`.
- **Ladder**: `LR` with ids cut to 12, then to 6, then without ids. Then `TB` with labels cut to the width left. If the lanes alone are too wide, the result is `TooWide`.

### Bounds and cost

| Kind | Bound | Work per placement |
|---|---|---|
| Gantt | `MAX_TASKS`; years −10000..10000 checked; day walk charged to `max_steps` | O(tasks + ticks); date resolution runs once, before the ladder |
| Timeline | `MAX_EVENTS` counts periods, events and sections | O(events) |
| gitGraph | `MAX_COMMITS`; `MAX_BRANCHES`; `order:` saturates at `i32` | O(commits × lanes) cells; no search |
| All | `MAX_SOURCE_BYTES`, `MAX_CELLS` (`TooLarge`), `MAX_WIDTH` | Ladders of 3 to 13 rungs |

Target: the median corpus input under 50 µs, and inputs at the limits under 10 ms natively.
The benches record the real numbers in `ARCHITECTURE.md` `## Time`.

### Measuring it: corpus, oracle, scoreboard

| | Timeline | gitGraph | Gantt |
|---|---|---|---|
| Corpus | 55, all accepted | 258: 234 accepted, 24 refused | 75, all accepted |
| Level A target | 55 of 55 | 258 of 258 | 75 minus listed divergences |
| Level B meaning | periods (section, text, events), title | commits (stable id, branch, parents, type, tags), branches in order | tasks (id, name, section, start, end, render end, tags), title |
| Scoreboard labels | periods, events, section titles | branch names, explicit ids, tags | task names, section titles |
| Arrowheads | none counted: full 15 | none counted: full 15 | none counted: full 15 |
| Crossings | as today | as today (lanes crossed by merges) | as today |
| Own check in tests | every event under its period | commits in sequence order on their lane | each bar starts within one column of its date's column |

Adding a kind to scoreboard `Kind::ALL` removes its row from "Kinds other tools draw that we don't yet" without extra work.
The baseline to beat at 80 columns is termaid, which draws 55 timelines, 247 git graphs and 66 gantts.

## Security

| Risk | Mitigation |
|---|---|
| Unbounded work from huge durations or all-days-excluded weeks | The day walk charges `max_steps` and stops at mermaid's 10000-day throw. Dates outside years ±10000 are `Invalid`. All arithmetic is checked. |
| Backtracking on hostile text | The lexers make one pass with no regex, as the existing parsers do. `after a b c …` ids are found through an index. |
| Forward-reference loops in `after` | At most 11 passes, as `getTasks` does. A task still unresolved after that is `Invalid`. |
| Huge `order:` or counts | `order:` saturates. Counts stop at the first item over a limit, as a lower bound. |
| `click href` or `call` | Read and dropped, never emitted, so no link or callback reaches the caller. |
| Untrusted text in errors | `Invalid` reasons quote the source, as documented on `Error` today. |
| Secrets, PII, authz | None: a pure library with no I/O. |

## Build order (TDD)

Every MR is based on `main` and opened once the previous one merged.
Each MR stays under 800 changed lines, fixtures and snapshots excluded.

**MR 0, `refactor/shared-title`** (about 150 lines)

1. **Title**: write a failing test for `title::Title::over` in `src/title.rs`, move it from `graph::draw`, and check that the graph snapshots stay unchanged. Done when `scripts/check` is green.

**MR 1, `feat/timeline-parse`** (about 600 lines)

2. **Lexer and grammar**: failing tests for each token rule, including an event `:` without a following space staying in the text. Done when the tests pass.
3. **Db and limit**: failing tests for continuation lines, an event before any period being `Invalid`, and `MAX_EVENTS` at and over the limit. Add `TooManyEvents` and its `is_limit` and `wasm/` entries.
4. **Agreement**: add `timelineMeaning` to `oracle.mjs`, commit `results/timeline.json`, then add `agreement.rs` as a failing test and make it pass. Add the `parse_timeline` fuzz target.

**MR 2, `feat/timeline-draw`** (about 600 lines)

5. **Layout**: failing tests for column width, wrap and the switch to vertical. Done when the `LR` and vertical forms place every event under its period.
6. **Draw and kind**: snapshots for `tests/timeline/diagrams.txt`, `a_diagram_draws_in_ascii_too`, and `corpus_diagrams_are_drawn_within_80_columns`. Change `HEADERS` and update the `kind.rs` unsupported test.
7. **Docs and bench**: `ARCHITECTURE.md`, `README.md`, the emphasis table, `benches/{corpus,limits}.rs`.

**MR 3, `feat/scoreboard-timeline`** (about 250 lines)

8. **Scoreboard**: a failing `expected.rs` test for `of_timeline`, then the `Kind` variant, a full run, and the regenerated `docs/comparison.md`.

**MR 4, `feat/git-parse`** (about 750 lines)

9. **Lexer and grammar**: failing tests on each statement, header forms, and `order: xyz` being refused.
10. **Db**: one failing test per mermaid error, in mermaid's order, plus the default cherry-pick tag and `MAX_COMMITS`/`MAX_BRANCHES` at and over their limits.
11. **Agreement**: `gitMeaning` with `stableIds`, `results/git.json`, and `agreement.rs` over 258 inputs. Add the `parse_git` fuzz target.

**MR 5, `feat/git-draw`** (about 700 lines)

12. **Layout**: failing tests showing that the link column before a child never holds a commit, and that lanes follow `order`.
13. **Draw**: snapshots for LR, TB, BT and every commit type, the LR to TB fallback at 40 columns, ASCII, and the corpus at 80 columns.
14. **Kind, docs, bench**, as in step 6 and step 7.

**MR 6, `feat/scoreboard-git`** (about 200 lines): step 8 for `git`.

**MR 7, `feat/gantt-time`** (about 700 lines)

15. **Calendar**: failing tests for days from civil and back, weekday, month add clamping (Jan 31 + 1M), and day durations rounding as dayjs does.
16. **dayjs parse**: failing tests for each token, strict rejection (`2014-1-6` against `YYYY-MM-DD`), the ISO fallback, and an unknown token being `Invalid`.
17. **d3 format**: failing tests for `%Y %y %m %d %e %H %I %M %S %L %p %a %A %b %B %j %%`. Any other directive is drawn as written.

**MR 8, `feat/gantt-parse`** (about 800 lines)

18. **Lexer and grammar**: case-insensitive keywords, `#` and `;` ending task data, `click` forms.
19. **Db**: tags in any order, the 1, 2 and 3 field forms, `after` taking the latest end, `until` the earliest start, unknown ids being `Invalid`, the excludes walk and its `TooComplex` at `max_steps`, the 11 passes, `vert` taking no row, and `MAX_TASKS`.
20. **Agreement**: `ganttMeaning` run with `TZ=UTC`, `results/gantt.json`, `agreement.rs` with its divergence list written out, and the `parse_gantt` fuzz target.

**MR 9, `feat/gantt-draw`** (about 800 lines; split `axis.rs` into its own MR if it goes over)

21. **Axis**: failing tests for tick choice by label width, a `tickInterval` that does not fit, and `topAxis`.
22. **Roles**: failing tests for `Paint::texture` per role and for ASCII fills. Add `Role::{Done, Active, Critical}` and the `wasm/` and plugin names.
23. **Layout and draw**: snapshots for the gutter, stacked form, milestone, `vert` and excluded tails, plus the corpus at 80 columns, the kind switch and the docs.

**MR 10, `feat/scoreboard-gantt`**: step 8 for `gantt`.

Each draw MR runs `scripts/wasm` and records `vt.wasm`'s size before and after in its description.

## Before and after

Before:

- MR 0 (`src/title.rs`) lands first, so each new kind draws its title through it.
- The first draw MR checks how mermaid's SVG shows tags and Markdown in each kind, and fills the emphasis table.

Deferred follow-ups:

- Read front-matter `config:` for `displayMode: compact` (3 gantts), `parallelCommits` (18 git graphs), `showCommitLabel`, `mainBranchName` (9) and `disableMulticolor`. Until then, level B lists these inputs as known differences.
- `Settings::today` for the today marker and the `after` fallback, if a caller asks for it.
- Shading of excluded days, and colour roles per section or branch.
- A CI budget on `vt.wasm`'s size.
- `measure` support for these kinds, if the scoreboard needs exact geometry.
- Move `gantt::time` to a shared module once a second kind reads dates.

## Unknowns resolved

| Question | Answer | Evidence |
|---|---|---|
| Can vt-graph draw a gantt? | No. It is unpublished, has no span bar or time axis, its axis is private, and its `Role` is its own enum. | vt-graph `Cargo.toml:3`, `src/xy/mod.rs:19-26`, `src/xy/axis.rs`, `src/role.rs:4` |
| Can vt-canvas draw sub-cell bars? | Yes: `fill_row(y, eighths, role)`. ASCII picks a fill per `Role::texture`. | vt-canvas 0.1.1 `src/canvas/fine.rs:24`, `src/glyph.rs:27,58-63`, `src/role.rs:5` |
| What in gantt reads the clock? | `after` or `until` with no known id, and the today line. Nothing else. | `ganttDb.js:345-347`, `:439-441`; `ganttRenderer.js:866-880` |
| Is the excluded-day walk bounded in mermaid? | Yes: it throws past 10000 extra days. | `ganttDb.js:271-283` |
| Timezone? | Local time throughout. ISO date-only fallback strings are UTC. | `ganttDb.js:359`, `:383` |
| Does timeline `TD` change mermaid's drawing? | No: it is parsed and stored, never read by the renderer. | `timeline.jison:20-22,55`; `timelineRenderer.ts` |
| Where does gitGraph use randomness? | Ids not given: `<seq>-<7 hex>`, drawn as labels. Cherry-picks and merges without an id are not labelled. | `gitGraphAst.ts:66-68,118,244,347`; `gitGraphRenderer.ts:331-348` |
| How many gitGraph db errors? | 13, in a fixed order. | `gitGraphAst.ts:140-367` |
| Corpus sizes and verdicts | gantt 75/75, timeline 55/55, git 234 accepted and 24 refused. At most 10 branches and 18 commits. | `oracle/results/parse.json`; `corpus/git/…74-should-render-commits-for-more-than-8-branches-usi.mmd` |
| How is a kind added to the oracle and scoreboard? | `MEANINGS` in `oracle.mjs`; `Kind` in `scoreboard/expected.rs` and its matches | `oracle/oracle.mjs:17-28`; `scoreboard/expected.rs:14-83,296-325`; `page.rs:398-404`; `results.rs:114-120` |
| Tests skipped in the packaged crate | Tests whose names contain `corpus`, `listed` or `spike` | `scripts/check` |
| Wasm size today | 1.0 MB raw, about 386 KiB gzipped, not tracked anywhere | `claude-plugin/vt.wasm` |

Upstream paths are at tag `mermaid@12.3.0`: `packages/mermaid/src/diagrams/{gantt,timeline,git}/` and `packages/parser/src/language/gitGraph/gitGraph.langium`.

## Settled questions

1. **Gantt task state**: new roles `Role::Done`, `Role::Active` and `Role::Critical`.
2. **`after` or `until` naming no task**: `Error::Invalid`; no `Settings::today`.
3. **Kind order**: timeline, then gitGraph, then gantt.
