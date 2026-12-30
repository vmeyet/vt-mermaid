# Architecture

This page holds what the code cannot tell you: how the parts fit, the rules that cross modules, and why the big choices were made.
How a module works is in its `//!` doc, and what it guarantees is in the names of its tests.
Read this page once, then the module docs of the kind you touch.

- [Pipeline](#pipeline)
- [Modules](#modules)
- [Rules across modules](#rules-across-modules)
- [Limits](#limits)
- [Fitting the width](#fitting-the-width)
- [Reading as mermaid does](#reading-as-mermaid-does)
- [Drawing a graph](#drawing-a-graph)
- [Drawing any kind](#drawing-any-kind)
- [Each kind](#each-kind)
- [Known differences from mermaid](#known-differences-from-mermaid)
- [Why it is built this way](#why-it-is-built-this-way)
- [Add a kind](#add-a-kind)
- [Times](#times)
- [Where to look](#where-to-look)

## Pipeline

```text
source ─► source::prepare ─► kind ─┬─► <kind>::parse ─► <kind>::diagram ─► graph ───────┬─► Canvas<Paint>
          (text as mermaid's       │   flowchart, state, class, ER, block,              │
           lexers get it)          │   architecture, requirement                        │
                                   ├─► <kind>::parse ─► diagram ─► layout ─► draw ──────┤
                                   │   sequence, journey, timeline, git, gantt, pie     │
                                   ├─► mindmap::parse ─► diagram ─► outline ────────────┘
                                   └─► Error::Unsupported, a kind mermaid knows and we do not draw
```

Inside `graph`, a diagram goes through `repeat` ─► `layout` ─► `port` ─► `route` ─► `edge_label` ─► `draw`.
A block diagram comes with its blocks already placed by `block::layout`, so it skips `graph::layout`.

## Modules

| Module | Job |
|---|---|
| `lib` | The public API: `render`, `render_with` and the re-exports |
| `error` | `Error`, every limit constant, and `first_fitting`, which tries placements until one fits |
| `settings`, `role`, `paint` | What a caller sets, and what each cell carries: a role, and the colours the source sets |
| `source` | What every parser shares: mermaid's preparation of the text, entities, YAML blocks, the lexer machines, the token cursor, URLs |
| `kind` | The table of every header mermaid knows, and how each kind is drawn |
| `flowchart`, `state`, `class`, `er`, `block`, `architecture`, `requirement` | `parse`, then `diagram`, which makes the graph drawn |
| `sequence`, `journey`, `timeline`, `git`, `gantt`, `pie` | Drawn their own way, end to end |
| `mindmap` | `parse`, then `diagram`, which makes an outline |
| `outline` | A tree of texts drawn with connectors; it knows no diagram kind |
| `graph` | Layout, edge routing and drawing for every graph; it knows no diagram kind |
| `label`, `markup`, `title`, `style` | Text cut into lines, its bold and code, a title over a drawing, CSS declarations as colours and lines |
| `bar` | A bar on a scale, for any chart with a value per row |
| `cell` | A count as a cell coordinate, never past the last one |
| `agreement` | Tests only: our parsers against mermaid's recorded results |

Outside `src/`, see [Where to look](#where-to-look).

## Rules across modules

- **Pure**: no file, environment, clock, randomness or printing, and no exit.
- **Same drawing everywhere**: no font is loaded, and a node is as wide as its label's columns.
- **Cells, not escapes**: each cell has a `Role` and, where the source sets one, an RGB colour; the caller picks the palette and writes the terminal.
- **Only vt-canvas's types** are in public signatures (`Canvas`, `GlyphSet`, `Run`, `Emphasis`): every vt crate hands back that cell format, so a caller needs no second dependency.
- **Texts are untrusted**: labels and error messages may quote the source.
  A `Url` is made only by `source::url`, so one that runs a script or holds a control character cannot reach a caller.
- **One pass**: a lexer uses no regex and never goes back over the source.
  A rule that looks ahead reads an index built once, or keeps the end it found, so 64 KiB of any mark takes linear time.
- **No deep call stack**: a parser keeps nesting on a stack of its own, and a later walk goes no deeper than `MAX_NODES` allows.
- **Styles never move a cell**: the layout does not read them, so `Styles::Ignored` gives the same drawing without colours or line kinds.
- **A graph kind has no drawing code**, and `graph` has no code for one kind: a new look is a value of `graph::diagram`, such as a `Figure`, a `Head` or a `GroupKind`.

## Limits

Input is untrusted and a call may not be interruptible, so work is bounded before it starts.
`src/error.rs` holds every limit with what it counts, and the crate's doc in `src/lib.rs` says what is left to callers.

- A parser stops at the first item over a limit, so the count in the error is a lower bound of what the source holds.
- `MAX_NODES` counts what each kind makes, not only what the source names:
  - state: start and end dots, notes, note groups and concurrent regions;
  - class: lollipops, notes and namespaces;
  - block: every column of a `space:<n>`;
  - architecture: groups and junctions.
- `MAX_NODES` therefore bounds nesting too.
- `MAX_STEPS` bounds layout and routing for all placements together.
  It counts steps because the library has no clock, so a refusal is the same on every machine.
- A step is one cell off a path search's queue; `error::MAX_STEPS` says how layout work counts.
- `wasm/` allows 800000 steps, because its host cannot stop a call: 0.15 to 0.35 s.
  A test there draws the corpus from 40 to 160 columns within it.
- Kinds drawn their own way have no step budget: the size limits and a short list of placements bound them.
  The exception is a gantt's walk over excluded days, which takes its steps from `max_steps`.

## Fitting the width

A drawing too wide is laid out again, tighter, until it fits; one that never fits is `Error::TooWide`, so the caller can show the source.
Each kind lists its placements in its `mod.rs`, the easiest to read first.

| Kinds | Placements, in order | At most |
|---|---|--:|
| Flowchart, state, class, ER, requirement | Loose; tight; labels wrapped at 20, then 14; ranks folded narrower and narrower; packed, without room for the links passing a rank | 38 |
| Architecture | The same, without turning the flow | 19 |
| Block | Loose; tight; labels wrapped at 20, then 14, as the source fixes the rows | 4 |
| Sequence | Labels wrapped narrower; heads closer; no space inside heads; long words broken | 61 |
| Journey | Table; each name over its score and actors; long words broken | 3 |
| Timeline | Across; down; the same two with long words broken | 4 |
| Git graph | Across with whole texts; down; across with cut texts | 3 |
| Gantt | Names in a gutter; a narrower gutter; each name over its bar | 3 |
| Pie | Shorter bars, labels wrapped; even shorter bars; both with long words broken | 4 |
| Mindmap | Long connectors; short ones; the same two with long words broken | 4 |

- A graph that flows sideways is also tried upright at each placement, and nothing in the drawing says it was turned.
- A long word is broken or cut, as `LongWords` says, only after every placement that keeps it whole.
  Graphs are the exception: their labels break a word past 30 columns from the start.
- A folded drawing whose edges cross is compared with a packed one, which wins with fewer crossings, or as many on fewer rows.
- The search stops when one edge finds no path in two placements (`Error::Unroutable`), or when the steps run out (`Error::TooComplex`).

## Reading as mermaid does

Each parser is mermaid 12.4.1's own, rewritten by hand, so a diagram means here what it means to mermaid.

| Part of `parse/` | Follows |
|---|---|
| `lexer` | The kind's `.jison` or `.langium` rules, in their order, the first that matches winning |
| `grammar` | The same file's grammar, read top-down |
| `db` | The kind's `*Db` or `*Ast` file: what each statement adds, merges or refuses |
| `agreement` | Our reading against the [oracle](oracle/README.md), on every corpus diagram of the kind |

- Agreement has two levels: A, the same sources are accepted and refused; B, the same meaning is read.
  Every corpus case agrees on both, and one that differs fails the test.
- So a strange rule in a lexer or a db is mermaid's: check mermaid's source before you "fix" it.
- Architecture diagrams, git graphs and pie charts have Langium grammars, all others jison ones; the two lexer machines share little.
- Beyond the corpus, some parsers were run against mermaid itself on mutated inputs: sequence, state, requirement, mindmap, journey, timeline, gantt and pie.
  What still differs is in [Known differences](#known-differences-from-mermaid).

## Drawing a graph

- **Layers**: ranks, crossing reduction, then coordinates, one group at a time, the innermost first.
  A group is one block of its parent, so its nodes always stay inside its frame.
- **Grid**: used when edges name their sides (architecture); each block goes past the side its neighbour names.
- **The block named first stays first**: a cycle is opened at the link leading back to it.
- **A label has its own room**: the layout keeps a place for it between two ranks, and the router keeps other edges out of it.
  When a label is lost, every edge is routed a second time, and the drawing that loses fewer labels is kept.
- **Loops and pairs are laid out, not searched for**: an edge from a block to itself, and two edges alone between two blocks, get straight lines and label room in advance.
- **Routing** is a cheapest path on the grid, one edge at a time, those between close blocks first.
  `graph/route/search.rs` prices a bend, a crossing, a cell beside a node, and so on.
- **Trunks**: edges that draw alike may share a line at one end.
  All edges leave a trunk before any joins it, so no line seems to lead from one source to another's target.
- **Lines cross only at a right angle**, never where one turns or ends, and never run along a node's border.
- **An arrow has a straight line behind it**: `──┐` over `▼`, never `──▼`.
- **Repeated edges** a reader could not tell apart are one line with a count, `×4`.
  If the counted drawing is not found, each repeat gets its line again.

## Drawing any kind

- **Titles**: a `title` statement wins over the front matter's, as mermaid sets the front matter's first.
  Mermaid draws none over a block or an architecture diagram, so neither do we, but for an architecture diagram's own statement.
- **Bold, italic and code** are read only where mermaid shows them, and written as they stand elsewhere:

  | Labels | Tags such as `<b>` | Markdown such as `**b**` |
  |---|---|---|
  | State, class, ER, requirement and mindmap labels | Read | Read |
  | Flowchart labels | Read | Only in a Markdown string |
  | Block labels, state composite titles, class namespaces and relation ends | Read | As written |
  | Class members, architecture labels | As written | Read |
  | Sequence, journey, timeline, git, gantt, pie, and every title | As written | As written |

- **Code** has its own role, since every cell is already in a monospace font.
- **Styles** draw `stroke`, `color`, `fill`, `stroke-width` from 3px (heavy) and `stroke-dasharray` (dashed); a cell shared by edges of different styles takes no colour.
  Flowcharts, state, class, ER, requirement and block diagrams share them; each parser keeps mermaid's order of precedence for its kind.
  A class, an entity or a block with a style draws it whole; a flowchart or ER subgraph, a composite state and a block composite take the border and the title's colour, not the fill, and with a fill the title keeps its role's colour, as its own was chosen to read on the fill.
- **Font Awesome icons** in a label that reads tags are drawn as symbols from `label::icon`, and left out when there is none.
- **Glyphs** should be one column wide everywhere, so a symbol of ambiguous width in Unicode is avoided where another reads as well (`◉`, not `◎`).
  The heads `▲ ▼ △ ▽`, the diamonds `◆ ◇`, the ring `⊕` and the dots `● ◐ ○` are ambiguous, but so are box lines; `GlyphSet::Ascii` is the way out.
  A browser takes a glyph its code font lacks from another font, at that font's width: `⬤` is two cells wide there, `⬥ ⬦ ⓘ` 1.7, so none is drawn.
- **Nothing is told by colour alone**: a gantt bar's state has its own ASCII fill, and a critical task's name is bold.
- **A role is added only where a caller would paint it differently**: a chart's `Role::Grid` is fainter than an `Edge`, on which its axis is drawn.
- **Parts told apart by number** share one role, `Role::Series(n)`, whatever the kind: the caller gives `n` a colour.
  A kind numbers them in the order drawn and starts over after as many as mermaid's theme has for it: 8 git branches, 11 mindmap branches, 12 timeline sections, 7 journey sections and 6 actors, 12 pie slices.

## Each kind

Each follows the grammar of the same name in mermaid 12.4.1.

- **Flowchart** (`flow.jison`): shapes map to the closest one vt-canvas has, else a rectangle.
  Only a pointed head draws an arrow; circle and cross ends draw none.
- **State** (`stateDiagram.jison`): a start is `●`, an end `◉`, a choice `◆`, and a fork a heavy bar.
  Concurrent regions are split by dashed lines; a note stands beside its state, or under it when that is too wide.
- **Class** (`classDiagram.jison`): boxes of compartments with UML heads: `△` inheritance, `◆` composition, `◇` aggregation.
  Children share one `△`; the classifiers `$` and `*` stay at the end of a member.
- **ER** (`erDiagram.jison`): an entity is a table, its columns aligned, and a comment wraps to keep rows within 60 columns.
  Crow's feet take two cells at each end.
- **Block** (`block.jison`): blocks fill the grid their source gives, row after row.
  A block fills its columns, but a circle, a diamond and an arrow pointing up or down keep their width.
- **Architecture** (`architecture.langium`): services on a grid, each edge through the sides it names.
  An icon is its name in brackets, `[database]`, as a cell cannot hold the picture; a junction is a dot, so it does not look like a crossing.
- **Requirement** (`requirementDiagram.jison`): boxes with their type over their name, dashed arrows named after the relation.
  `contains` is a solid line from a crossed ring, `⊕`.
- **Sequence** (`sequenceDiagram.jison`): one event after the other, a row apart.
  A `rect` and a `box` fill their area and border it; what stands on the fill takes no colour, so the caller picks one that reads there.
  Heads and notes are not filled, as mermaid fills them with its theme's colours.
  A lifeline stops behind a message or a frame instead of crossing it, and is heavy while its participant is active.
- **Mindmap** (`mindmap.jison`): an outline, not a picture, so a reader can tell each topic's parent; tests read the parents back from the drawing.
  A branch's series is on its lines and its first topic; topics under it keep the text colour, as colours of a palette read badly in long texts.
- **Journey** (`journey.jison`): one row per task, its score as five marks, `●●●○○`, as mermaid draws a face and no number.
  A half has a mark of its own, `●●●◐○` for 3.5, and any other fraction is drawn at its nearest half.
  The number follows only when the marks do not say it: `●●●◐○ 3.7`, `●●●●●+ 7`, `○○○○○ -2`.
  A score that is no number is its text alone, and one left out is blank, though mermaid reads it as 0.
- **Timeline** (`timeline.jison`): periods side by side over their events, or down an axis.
- **Git graph** (`gitGraph.langium`): a lane per branch; an `LR` graph too wide goes down like `git log --graph`.
  Down comes before cutting texts, so a wider terminal never shows less of a text than a narrower one.
  A lane is its branch's series; from lane to lane a link is the branch's that starts or is merged there, as in mermaid.
  Every link turns in the slot before its commit, where no commit ever stands, so no search is needed.
- **Gantt** (`gantt.jison`): bars to an eighth of a column, names beside them or over them, since text inside a one-row bar cannot be read.
  Ticks take the finest of d3's intervals whose labels fit.
  Each has a dotted line up behind the bars, as mermaid's grid, never over one; a `vert` marker's dashed line takes its place.
  There are none where names go over their bars, nor closer than 5 columns apart: there they hide more than they tell.
- **Pie** (`pie.langium`): a row per slice in the source's order, its bar on the largest's scale.
  Every slice has its row and, above zero, a bar of an eighth at least.
  A percentage has one decimal, or is `<0.1%` or `>99.9%` rather than none or all.

## Known differences from mermaid

Reading:

- Front matter that is not valid YAML is accepted: we read only the settings we need from it.
- An `@{ … }` block over several lines may be read differently in a sequence diagram.
- Mermaid's sanitizer cuts a text at an unclosed tag; we keep it.
- A line separator (U+2028) before a comment line is not a line start here.
- Block: a link after a link (`a --> b --> c`) is refused, where mermaid keeps only the last one, from a block without an id.
- Gantt: `after` or `until` naming no task is refused, where mermaid takes today's date.
- Gantt: a `dateFormat` with a dayjs token we did not port is refused, and an unknown `axisFormat` directive is written as it stands.
- Gantt: a date left out by `dateFormat` is 1970-01-01, where dayjs takes today's; a year stays within -10000 to 10000.

Settings:

- Only the title, `inheritDir`, `mainBranchName` and `mainBranchOrder` change a drawing.
  A row or a column that is not a whole number is refused, as in mermaid, though no diagram is laid out by it.
  Themes, `parallelCommits`, `showCommitLabel`, `showBranches` and a gantt's `displayMode: compact` are not followed.

Drawing:

- Flows that go sideways may be turned upright to fit the width.
- `~~text~~` in Markdown stays as written, where some of mermaid's labels drop the text.
- A fill under half opacity is not drawn: it barely shows in mermaid, and would be a solid block here.
- A URL also loses line separators and the marks that turn text right to left, so it cannot read as another one.
- A `click` links nodes in flowcharts only; in state and class diagrams it is read and left out, and callbacks never run.
- Class members show icons as written, where mermaid draws them.
- Block: each column is as wide as its own widest block, where mermaid makes all columns alike, so more fits the width.
  `columns 0`, on which mermaid fails, is one row.
- Architecture: alignments give at most 150 links, the rest are left out.
- State: a composite's own `style` draws, as in mermaid 13, where mermaid 12 leaves it out.
- Requirement: a box takes its classes, then its own `style`, where mermaid applies them in the order written.
- Class: a `classDef` written before the class is given draws, as in mermaid 13, where mermaid 12 loses it.
  A class is told by its whole name, where mermaid also takes a name that holds it: `hot` for `hotter`.
- Mindmap: a topic's shape and class are not drawn, as the shape is decoration and the class is styled by the page.
- Journey: a section's number is on its name alone, as marks in its colour would read as good or bad scores.
  Actors are numbered after the sections, so the two differ while the caller has colours left, where mermaid has a palette for each.
- Timeline: a section's number is on its title and its boxes or its axis, not on its texts.
  Without sections nothing is numbered, where mermaid colours each period, which tells nothing.
- Journey: mermaid 13 draws `-2` as 0, `7` as 5 and text as 3; we show what was written.
- Timeline: `timeline TD` is drawn down, where mermaid 12 reads it and ignores it.
- Timeline: each period is drawn once, where mermaid draws it under every section of the same name.
- Pie: mermaid leaves slices under 1% out of its circle and rounds percentages; the circle's settings are not followed.
- Git graph: ids that mermaid makes up are not drawn, as they hold random digits.
- Gantt: the today line, `click` and the shading of excluded days are not drawn.
- Mermaid 12 leaves the front matter's title out of timelines and mindmaps, and drops repeated architecture edges; we draw both, as mermaid 13 does.

## Why it is built this way

- **Parsers written by hand, not a dependency**: the crate used before accepted and refused only 96% of the corpus's flowcharts and 79% of its sequence diagrams as mermaid does.
- **Routing on the grid, not on a picture scaled down**: the router sees every cell, so lines and labels do not overlap after rounding.
- **Charts wait for vt-graph**: xychart and sankey are planned for that crate, which is not published yet.
  Gantt and pie charts stay here: one needs a time axis, the other only rows.
- **Our own calendar**: milliseconds since 1970 in UTC cover what gantt charts need, so no date crate is pulled in.
- **A bar starts at the edge, the middle or the last eighth of a cell**: the glyphs between those are missing from many terminal fonts.
- **A URL per node, not per text**: every cell of the node is linked, and vt-canvas can hold a URL for each of the most nodes allowed.

## Add a kind

1. Record what mermaid makes of the corpus: add its meaning to `oracle/oracle.mjs` and commit the results.
2. Write `src/<kind>/parse/`, with its `agreement` test, until every corpus case agrees.
3. Bound it: reuse a limit or add one to `src/error.rs`, with a test at the limit and one over it.
4. Choose the path: a graph kind only needs `diagram`; another needs `layout` and `draw` too.
   Write down what a reader must be able to tell from the drawing, then test that.
5. Turn it on in `kind::HEADERS`, and add snapshots from `tests/<kind>/diagrams.txt`.
6. Add its fuzz target and its entries in both benches: a test in `src/agreement.rs` fails until they are there.
7. Add it to the scoreboard, whose `Kind` the compiler follows, and to the README: a source in `tests/readme/`, its drawing and a row of scores, which tests check.
8. Run `scripts/wasm` and commit the build.

[`docs/specs/next-kinds-and-mermaid-13.md`](docs/specs/next-kinds-and-mermaid-13.md) proposes which kinds come next.

## Times

The fastest samples of one `cargo bench --bench limits`, on an Apple M5 that other builds also used.
They say how inputs compare, not how fast a quiet machine is: another run took up to twice as long.
[`docs/comparison.md`](docs/comparison.md#speed) times every kind on the corpus: the median is under 0.1 ms and the slowest diagram takes 37 ms.

| Input at a limit | Result | Time |
|---|---|--:|
| 64 KiB of flowchart edges | Refused by the parser | 4 ms |
| 200 flowchart nodes with 150 edges | Drawn | 43 ms |
| 200 ER entities with 150 relationships | Drawn | 69 ms |
| 200 blocks with 150 edges across the grid | `Unroutable` | 228 ms |
| 1000 messages between 50 participants, at 80 columns | `TooWide` after every placement | 182 ms |
| `benches/inputs/fuzzed-subgraphs.mmd`, 19 subgraphs and 149 edges | Drawn, nearly every step spent | 416 ms |
| 64 KiB of a mark lexers look ahead from | Drawn or refused | 16 ms at most |

Routing takes nearly all the time of a graph, and more with every placement tried.

## Where to look

| For | Look at |
|---|---|
| What mermaid makes of an input | [`oracle/`](oracle/README.md), on the inputs of [`corpus/`](corpus/README.md) |
| How a kind is drawn | Its snapshots in `src/<kind>/snapshots/`, of the diagrams listed in `tests/<kind>/diagrams.txt` (flowcharts: `tests/spike/flowcharts.txt`) |
| What makes a graph drawing correct | `graph::measure`: its level C checks (texts whole, edges joined, nothing on top of anything) hold on the listed diagrams |
| How we compare with other tools | [`scoreboard/`](scoreboard/README.md), which writes [`docs/comparison.md`](docs/comparison.md) |
| Panics and slow inputs | [`fuzz/`](fuzz/README.md); its parsers are exported only under `--cfg fuzzing` |
| The JSON the WebAssembly build returns | The `//!` doc of `wasm/src/lib.rs` |
| The Claude Code mod | [`claude-plugin/`](claude-plugin/README.md), and the comments of its `hooks/register.tsx` |
| The committed `vt.wasm`, and releases | [`RELEASING.md`](RELEASING.md) |
| The published package | `include` in `Cargo.toml`, tested by `scripts/check-package`: its tests must pass without the corpus, the oracle or the listed diagrams, so tests reading those say `corpus`, `listed` or `spike` in their names |

The `measure` feature exists for the scoreboard: it is hidden from the docs and not part of the API.
The library depends on vt-canvas alone; only `wasm/` needs wasm-bindgen and serde_json.
