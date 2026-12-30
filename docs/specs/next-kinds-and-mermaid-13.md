# Next kinds and mermaid 13

Status on 2026-12-29: a proposal to consider, not a build plan.
Each kind still gets its own check of mermaid's grammar and of our corpus before code is written.

## TL;DR

- mermaid 13.0.0 (2026-12-16) is a TypeScript rewrite that draws every built-in kind as text, so it is now a competitor as well as our reference.
- Its design page [D931](https://github.com/mermaid-js/mermaid/blob/mermaid%4013.0.0/v13/docs/decisions/D931.md) gives a target drawing and a reading check for many of the kinds we do not draw: borrow those, not the code.
- Several kinds need rows or an outline rather than a layout engine, so mindmap and journey come right after `requirement`.
- The parsers follow mermaid 12.4.1.

## Order of work

| # | Work | Why here |
|---|---|---|
| 1 | `requirement`, against mermaid 12.3.0 | Done. The largest undrawn kind other than agentflow and usecase, and it reuses the graph layout. |
| 2 | Arrowheads `► ◄ ▲ ▼` in place of `▸ ◂ ▴ ▾` | Done, with vt-canvas 0.3.0. Hollow heads are now `▻ ◅ △ ▽`. |
| 3 | Sync corpus, oracle and parsers to mermaid 12.4.1 | Done: see [Sync](#sync-with-mermaid). |
| 4 | mermaid 13's text output on the scoreboard | Done: see the [scoreboard](../../scoreboard/README.md#tools). Shows where we lead and where we do not. |
| 5 | `mindmap`, then `journey` | Done; `mindmap` is drawn by `outline`, which `ishikawa` can share. Small drawings with a clear target. |
| 6 | Move to mermaid 13's rules one kind at a time, `block` last | `block` holds most of the recorded differences. |

Arrowheads: `▲ ▼` are of ambiguous width in Unicode, but so are the box lines already drawn, so they add no new kind of breakage.
The README sends terminals that draw such characters two columns wide to `GlyphSet::Ascii`.
The glyphs are still to be checked in a few common terminals.

## Drawing ideas per kind

"Theirs" is the form D931 or [`ascii.md`](https://github.com/mermaid-js/mermaid/blob/mermaid%4013.0.0/v13/docs/ascii.md) describes.
"For us" is a first guess, not checked against each grammar.
Inputs are counted in our corpus, at mermaid 12.4.1.

Before copying mermaid 13's own text drawing of a kind: those of mindmap, ishikawa, journey, packet, pie, radar and venn are good models, those of sankey, xychart, wardley and swimlane poor ones.

### Rows and outlines

| Kind | Inputs | Theirs | The drawing must let a reader | For us |
|---|--:|---|---|---|
| mindmap | 95 | Outline with branch connectors, siblings in order | Tell two nodes of the same name apart by their path | Done: their form, plus icons, emphasis and lines up to 80 columns |
| ishikawa | 18 | The effect in a box, its causes as an outline below, no fishbone | Follow a cause up to the effect | Small, shares mindmap's outline |
| journey | 24 | A heading per section, a row per task: score, dots, actors | Read each task's score and who took part | Done: their form, plus column heads, aligned actors, and a number only for a score its marks cannot say |
| pie | 66 | A bar per slice on one scale, with its percentage | Compare slices, zero and tiny ones included | Done: bars on the scale of the largest slice, to an eighth of a column, percentages to a tenth, and labels wrapped to the width; `bar` can draw radar's |
| radar | 36 | A row per axis, a column per curve, value and bar | Find the best curve on each axis | Small |
| venn | 48 | A column per set, a row per declared set or overlap | See which sets an overlap joins | Small |

```text
Plan                          Onboarding   Score  Actors
├── Build                     Sign up      ●●○○○  Lia
│   └── Cost                  First run    ●●●●○  Lia, Bo
└── Run
    └── Cost
```

```text
Tea     ██████  75%  [3]      Region       A  B  C   Size
Coffee  ██      25%  [1]      A            x         10
                              Innovation   x  x  x    2
```

### Reusing a layout we have

| Kind | Inputs | Theirs | The drawing must let a reader | For us |
|---|--:|---|---|---|
| sankey | 30 | Left-to-right network, the exact amount on each link | Trace each flow and read its amount | Medium, may fit the `graph` layout |
| zenuml | 19 | Sequence conventions, with frames for `try`, `catch` and `finally` | Place each call in its frame | Medium: the drawing is the sequence one, but the parser is new and our oracle does not load zenuml |

### Grids and frames

| Kind | Inputs | Theirs | The drawing must let a reader | For us |
|---|--:|---|---|---|
| packet | 26 | Two columns per bit, bit numbers above each row | Read each field's first and last bit | Small |
| kanban | 46 | Columns side by side, cards stacked inside | See each card's column, ticket and assignee | Medium |
| cynefin | 32 | Four domains around Confusion, transitions listed below | Find each item's domain | Medium |
| treemap | 52 | Nested rectangles sized by weight, a key for the tiny ones | Compare areas, and name every tile | Medium |

### Charts and maps

| Kind | Inputs | Theirs | The drawing must let a reader | For us |
|---|--:|---|---|---|
| xychart | 118 | Bars and lines on labelled axes, a key where marks meet | Tell a negative, a missing and a zero value apart | Large |
| quadrant | 49 | Four quadrants, numbered points, a key below | Name every point, even two on one cell | Medium |
| wardley | 49 | Components at their coordinates, links between them | See which is higher and which is more evolved | Large |
| eventmodeling | 35 | Frames in time order on lanes, links between them | Trace an event back to its sources | Large |

Not studied yet: agentflow (296), usecase (206), swimlane (119), railroad (112), tree-view (65), c4 (61) and info (8).

## Rules worth taking

- **State the reading task first.** Write down what a reader must be able to tell from the drawing, then test that, on top of the snapshot.
- **Make the test fail on a wrong link.** For a merge or a relation, moving an end to the wrong node must break it.
- **Use a numbered key when cells run out.** One marker in the crowded cell, and a key naming everything there.
- **Never lose the small ones.** Zero, tiny and repeated items keep a name.

## What we do not take

- **Their graph routing.** It lays out boxes, snaps lines to cells, then repairs collisions, and lines it cannot repair overlap with a warning. We route on the grid.
- **Cutting text.** They cut a requirement's values at 40 columns; we keep texts whole.
- **Drawing past the width.** They return a drawing that is too wide with a warning; we return `Error::TooWide`.
- **A code port.** The code is tied to their parsers and layout model. It is MIT, so any code that is ported keeps their notice.

## Sync with mermaid

- **12.4.1** (2026-12-01): flowcharts accept a space before `@{`, and state and ER diagrams guard against groups containing each other. A `row` or a `column` on a grid must be a whole number. A class and a namespace may share a name. No other kind we draw changed.
- **13.0.0**: new parsers. mermaid records where each kind differs from v12 in `packages/conformance/divergences/<kind>.json`, on its own test set rather than on our corpus:

| Kind | Recorded differences |
|---|--:|
| block | 180 |
| requirement | 20 |
| flowchart | 14 |
| sequence | 13 |
| architecture | 10 |
| state, gitGraph | 7 each |
| gantt, timeline | 3 each |
| er, class | 1 each |

## Open questions

1. Do sankey and xychart belong here or in vt-graph? `ARCHITECTURE.md` plans them for vt-graph, which it lists as unpublished. The `graph` layout for sankey would not need it; xychart gains the most from it.
2. How far do we follow v13 where it accepts what v12 refused? Many block differences are of that sort.
3. How is zenuml checked, as the oracle rejects every zenuml input today?
