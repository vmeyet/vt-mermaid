# Architecture

`vt-mermaid` is one library crate: Mermaid diagrams drawn as text on a vt-canvas grid.
`wasm/` builds it for WebAssembly, outside the published package, for the Claude Code mod in `claude-plugin/`.
This page says how the code is laid out today.
When a module or a boundary changes, change this page in the same change.

- [Overview](#overview)
- [Contract](#contract)
- [Limits and how work is bounded](#limits-and-how-work-is-bounded)
- [Step 1: prepare the text and find the kind](#step-1-prepare-the-text-and-find-the-kind)
- [Step 2: parse as mermaid does](#step-2-parse-as-mermaid-does)
- [Step 3: lay out and draw a graph](#step-3-lay-out-and-draw-a-graph)
- [Step 3, sequence diagrams: lay out and draw](#step-3-sequence-diagrams-lay-out-and-draw)
- [Step 3, timelines: lay out and draw](#step-3-timelines-lay-out-and-draw)
- [Step 3, mindmaps: lay out and draw](#step-3-mindmaps-lay-out-and-draw)
- [Step 3, journeys: lay out and draw](#step-3-journeys-lay-out-and-draw)
- [Step 3, git graphs: lay out and draw](#step-3-git-graphs-lay-out-and-draw)
- [Step 3, gantt charts: lay out and draw](#step-3-gantt-charts-lay-out-and-draw)
- [How each graph kind is drawn](#how-each-graph-kind-is-drawn)
- [Time](#time)
- [Tests, corpus and tools](#tests-corpus-and-tools)
- [Dependencies](#dependencies)

## Overview

The path from source to cells, drawn by vt-mermaid itself:

```text
                                           ┌────────┐
                                           │ source │
                                           └───┬────┘
                                               │
                                               │
                                               ▼
                                      ┌─────────────────┐
                                      │ source: prepare │
                                      └────────┬────────┘
                                               │
                                               │
                                               ▼
                                            ╱──────╲
                                            │ kind │
                                            ╲┬─┬─┬─╱
               ┌─────────────────────────────┘ │ └──────────────────────────┐
  flowchart, state, class, ER…             sequence                     any other
               ▼                               ▼                            ▼
       ┌────────────────┐         ┌──────────────────────────┐    ┌────────────────────┐
       │ parse, diagram │         │ sequence: parse, diagram │    │ Error::Unsupported │
       └───────┬────────┘         └────────────┬─────────────┘    └────────────────────┘
               │                               │
               │                               │
               ▼                               ▼
┌─────────────────────────────┐    ┌────────────────────────┐
│ graph: layout, port, route, │ ┌──┤ sequence: layout, draw │
│      edge_label, draw       ├┐│  └────────────────────────┘
└─────────────────────────────┘││
                               ││
                               ││
                               ▼▼
                    ┌───────────────────────┐
                    │ Canvas of Paint cells │
                    └───────────────────────┘
```

Block diagrams take the graph path, their blocks placed by `block::layout` where the source puts them instead of by `graph::layout`.
Architecture diagrams take it too, their services placed by `graph::layout` on a grid, past the sides their edges name.
User journeys, timelines, git graphs and gantt charts take the sequence path: their own parse, diagram, layout and draw.
Mindmaps do too, laid out and drawn by `outline`.

### What the crate owns

- Mermaid source to a text drawing, one diagram kind at a time: flowcharts, sequence, state, class, ER, block, architecture and requirement diagrams, mindmaps, user journeys, timelines, git graphs and gantt charts today.
- Laying a graph (a flowchart, a state, class, ER or requirement diagram) out in layers on the grid, then routing its edges on the grid.
- Placing a block diagram's blocks on the grid its source lays out, then routing its edges as a graph's.
- Placing an architecture diagram's services on a grid from the sides its edges name, then routing each edge through those sides.
- Laying a sequence diagram out: each participant's column, then each event on rows of its own.
- Laying a timeline out: its periods side by side in columns over their events, or one under the other along an axis.
- Laying a mindmap out: an outline, each topic on lines of its own under its parent.
- Laying a user journey out: a row per task under its section, its score and actors in columns, or under its name.
- Laying a git graph out: a lane per branch, its commits along the lanes in the order made, across or one per row.
- Laying a gantt chart out: each task's bar on a time axis, to an eighth of a column, its name beside it or over it.
- Chart kinds (xychart, pie, sankey…) are planned to go to vt-graph, a crate not published yet; today they are `Error::Unsupported`.

### What it never does

- Read files, the environment or the clock; print; exit the process.
- Write ANSI escapes or pick colours: it hands back cells with colour roles, and the RGB colours the source's styles set, and the caller maps them and writes the terminal.
- Let a dependency's type into a public signature, except vt-canvas's `Canvas`, `GlyphSet`, `Run` and `Emphasis`.
  They are the cell format every vt crate hands back, re-exported so a caller needs no second dependency.
- Load a font: a node is as wide as its label's columns, so the drawing is the same on every machine.

### Modules

| Module | Job |
|---|---|
| `lib` | `render`, `render_with`, and the re-exports |
| `error` | `Error` and every limit constant |
| `settings` | `Settings`, `LongWords` and `Styles` |
| `role` | `Role`, what each cell is drawn for: `Node`, `Edge`, `Label`, `Group`, `Code` for text inside `<code>`, `Done`, `Active` and `Critical` for a gantt chart's bar in that state, and `Plain` for empty cells; each bar's state fills with a character of its own in ASCII |
| `paint` | `Paint`, each cell's `Role`, whose ASCII texture it takes, and the `Rgb` colours the source's styles set for it and behind it |
| `style` | A part's styles (`classDef`, `style`, `linkStyle`) read as CSS declarations into the colours and the line kind it draws in |
| `source` | What every kind shares before its own parser: `prepare`, `entity`, `direction` (the lines naming a `direction`, found once for the five jison lexers reading them, and the four names most take), `jison` (the machine seven jison lexers run on: a stack of start conditions, one rule matched at a time), `cursor` (reads tokens one at a time for a grammar), `grid` (the settings placing nodes on a grid), `yaml` (`@{ … }` blocks, and a setting the front matter or a directive writes), `unicode` (letters the lexers read), `lexer` (what every lexer reads alike: runs of text, lines, keywords as written or in any case, and the terminals every Langium grammar imports), `url` (the URL a `click` links a node to) |
| `kind` | One table of every header mermaid knows, and how each kind is drawn |
| `label` | Text cut into lines: where the source breaks it, then wrapped at spaces, or a list between its items; each line written with its emphasis; `label/icon` draws Font Awesome icons, and those CSS classes name, as symbols |
| `markup` | Emphasis written in a label, HTML tags or Markdown: left out of the text, kept as each character's `Mark` |
| `title` | A diagram's title over its drawing: `label` wraps it, `Title` centres each line, a row between them and the drawing, and `Titled` is the canvas a kind drawn its own way draws on, under its title |
| `cell` | `cell`, a count or a width as a cell coordinate, saturating at `u16::MAX` |
| `agreement` | Tests only: reads the corpus and the oracle's results, and lists where a kind's parser and mermaid differ |
| `flowchart`, `state`, `class`, `er`, `requirement` | Each kind's `parse` (and its `agreement` test) and `diagram`, which turns mermaid's db into the graph drawn |
| `graph` | What the graph kinds share: `diagram`, `containment`, `layout`, `port`, `route`, `budget`, `edge_label`, `shape`, `repeat`, `draw`, `measure` |
| `sequence` | Sequence diagrams, end to end: `parse` (and its `agreement` test), `diagram`, `layout`, `draw` |
| `block` | Block diagrams' `parse` (and its `agreement` test), `diagram`, which turns mermaid's db into the graph drawn and the grid it fills, and `layout`, which places the blocks on that grid |
| `architecture` | Architecture diagrams' `parse` (and its `agreement` test) and `diagram`, which turns mermaid's db into the graph drawn on a grid |
| `mindmap` | Mindmaps' `parse` (and its `agreement` test) and `diagram`, which turns mermaid's db into the outline drawn |
| `outline` | A tree of texts drawn as an outline, end to end: `layout` and its draw; it knows no diagram kind |
| `journey` | User journeys, end to end: `parse` (and its `agreement` test), `diagram`, `marks`, `layout`, `draw` |
| `timeline` | Timelines, end to end: `parse` (and its `agreement` test), `diagram`, `layout`, `draw` |
| `git` | Git graphs, end to end: `parse` (and its `agreement` test), `diagram`, `layout`, `draw` |
| `gantt` | Gantt charts, end to end: `parse` (and its `agreement` test), their dates in `time` (`date`, the calendar, `axis_format`, tick labels, `date_format`, dates read and written as `dateFormat` says, `date_text`, dates read as `new Date` reads them, and `excludes`, days a task skips), `diagram`, `axis`, `layout`, `draw` |

## Contract

### Calls

- `render(source, max_width)` returns the drawing as a `Canvas`, at most `max_width` columns wide.
  A `max_width` over vt-canvas's 1000 columns (`MAX_WIDTH`) counts as 1000, in `Settings::new` and again in `render_with`, as the field is public.
- `render_with(source, settings)` does the same as `Settings` say: `max_width`, `long_words`, `Break` unless set, `max_steps`, `MAX_STEPS` unless set and at most, and `styles`, `Drawn` unless set.
  `max_steps` is how a host that cannot interrupt a call, as `wasm/`, keeps it short.
- A flowchart with nothing after its header (`graph`) is an empty canvas, 0 by 0: mermaid accepts it and draws nothing.

### The fit ladder

A drawing too wide is laid out again, tighter, until it fits.

**Flowcharts, state, class, ER and requirement diagrams** (`graph`).
A drawing too wide, or with an edge left without a path, is tried in this order:

1. Loose, then tight.
2. Tight with node labels wrapped at 20, then 14 columns.
3. The ranks going down folded to 8, 7, 6, 5 and 4 eighths of the width.
4. Folded again to 8 down to 2 eighths, with labels wrapped at 14.
5. Packed to 8, 6 and 4 eighths, without room for the links passing a rank.

Each is tried as written, then turned upright when it or one of its groups flows sideways: right becomes down, left becomes up.
The drawing does not say it was turned.
A folded drawing whose edges cross is weighed against the first packed placement that fits, which is kept when it draws with fewer crossings, or as many on fewer rows.
A fold cuts ranks until the drawing fits, often deeper than packing needs: packing keeps the ranks whole and only drops the room for the links passing them.
That is at most thirty-eight placements, each routed only when its blocks fit.
A placement met again, the same blocks of the same diagram wrapped and turned the same, takes its layout's steps and comes to its earlier error without being routed again: a narrower fold often places the blocks as the one before it did.

- One still too wide is `Error::TooWide`, so the caller can fall back.
- The ladder stops once the same edge found no path in two placements (`Error::Unroutable`).
- It also stops once every placement together took `max_steps` steps, 6 million at most (`MAX_STEPS`, `Error::TooComplex`).
  A folded drawing weighed against a packed one is kept once the steps run out, or once the packed one took twice the steps the ladder took to the folded one.
  A path search takes a step for each cell off its queue; a layout, counted once laid out, a step for every two cells the placement covers, as it takes about as long, and one for every 8 places and links each pass of its ordering sweeps visits.
  A placement too wide or too large is refused before its layout is counted, so it takes none of the steps.
  The searches share their memory (`graph::budget`), a stamp per state telling one search's costs from the last.

**Block diagrams** (`graph`, placed by `block::layout`).
Steps 1 and 2 alone, as the source fixes the rows: four placements at most, then `Error::TooWide`; the same stops apply.

**Architecture diagrams** (`graph`, on a grid).
The same rungs; folded, the services and groups of the whole diagram go one under the other where their edges put them side by side, and packed, those inside every group too.
A grid has no ranks to turn, so that is at most nineteen placements.

**Sequence diagrams.**

1. Labels as written, then wrapped at spaces to 60, 48, 40, 32, 26, 20, 16, 12, 10, 8 and 6 columns, a word up to 30 columns kept whole.
2. The same with heads 1 space apart instead of 3.
3. The same with no space inside a head around its name.
4. Wrapped to 30 columns down to 6, one at a time, every word wider than the lines broken or cut as `long_words` says.

That is at most sixty-one placements, each a few passes over the events.
One still too wide is `Error::TooWide`.

**Timelines.**

1. Across, a word up to 30 columns kept whole.
2. Down, the same.
3. Across, every word wider than its lines broken or cut as `long_words` says.
4. Down, the same.

A `TD` timeline skips the two across.
That is at most four placements, each one pass over the events; one still too wide is `Error::TooWide`, with the narrowest width tried.

**Mindmaps** (`outline`).

1. Connectors 4 columns long (`├── `), a word up to 30 columns kept whole.
2. Connectors 2 columns long (`├ `), the same.
3. Long connectors, every word wider than its lines broken or cut as `long_words` says, one up to 10 columns kept whole.
4. Short connectors, the same.

That is at most four placements, each one pass over the topics; one still too wide is `Error::TooWide`, with the narrowest width tried, which fits.

**Journeys.**

1. A table, a word up to 30 columns kept whole, unless the names or the actors would wrap to under 16 columns.
2. Each name on rows of its own over its score and actors, the same word kept whole.
3. The same, every word wider than its lines broken or cut as `long_words` says, one up to 10 columns kept whole.

That is at most three placements, each a few passes over the tasks; one still too wide is `Error::TooWide`, with the narrowest width tried, which fits.

**Git graphs.**

1. Across, every text whole.
2. Down, texts cut only past the width left of the lanes.
3. Across, ids and tags cut to the most columns that fit, 4 at least, and branch names to 20.

Down comes before cutting texts across, so a wider terminal never shows less of a text than a narrower one.
A `TB` or `BT` git graph is only drawn down.
That is at most three placements, each a few passes over the commits; one still too wide is `Error::TooWide`, with the narrowest width tried.

**Gantt charts.**

1. Names in a gutter as wide as the widest, wrapped to half the width or to 30 columns, whichever is more, on 3 rows at most.
2. The same, wrapped to half the width or to 16 columns.
3. Each name on rows of its own over its bar, wrapped to the whole width.

Each needs 10 columns of bars at least: that is at most three placements, each one pass over the tasks and the ticks; one still too wide is `Error::TooWide`, with the narrowest width tried.

### Hidden extras

- The `measure` feature adds `measure(source, max_width)` for flowcharts, state, class, ER, block, architecture and requirement diagrams: crossings, bends, edge cells, cells beside a node, labels on another edge's line or with their own line under an end, arrows crowding one side, edges into one block running side by side, and level C violations, read from where each part went.
  It exists for the [scoreboard](scoreboard/README.md), is hidden from the docs, unstable and not part of the API.
- Built with `--cfg fuzzing`, as cargo-fuzz builds, the crate adds each parser alone within the limits, for `fuzz/`:
  `read_flowchart`, `read_state`, `read_class`, `read_er`, `read_block`, `read_architecture` and `read_requirement` return `GraphCounts`; `read_sequence` returns `SequenceCounts`; `read_mindmap` returns `MindmapCounts`; `read_journey` returns `JourneyCounts`; `read_timeline` returns `TimelineCounts`; `read_git` returns `GitCounts`; `read_gantt` returns `GanttCounts`.
  No feature turns them on, so they are no part of the API; `scripts/check` lints them with `cargo clippy --lib -- --cfg fuzzing`.

## Limits and how work is bounded

Every limit is an `Error` the caller can match, and `Error::is_limit` tells it from the other refusals.

| Constant | Value | Counts |
|---|--:|---|
| `MAX_SOURCE_BYTES` | 64 KiB | Bytes of source |
| `MAX_NODES` | 200 | Nodes and subgraphs together |
| `MAX_EDGES` | 150 | Edges, invisible links included |
| `MAX_AREA` | 250000 | Cells of the routing grid |
| `MAX_CELLS` | 1000000 | Cells of the canvas |
| `MAX_PARTICIPANTS` | 50 | Participants of a sequence diagram |
| `MAX_MESSAGES` | 1000 | Messages of a sequence diagram, notes, activations and the starts, sections and ends of blocks included |
| `MAX_EVENTS` | 1000 | Sections, periods and events of a timeline together |
| `MAX_COMMITS` | 1000 | Commits a git graph makes, merges and cherry-picks included |
| `MAX_BRANCHES` | 50 | Branches of a git graph, `main` included |
| `MAX_TASKS` | 1000 | Tasks of a gantt chart, `vert` markers included, or of a user journey |
| `MAX_TOPICS` | 1000 | Topics of a mindmap, its root included |
| `MAX_STEPS` | 6000000 | Cells the path searches take off their queues, half the cells of each layout and an eighth of the places and links its ordering passes visit, over every placement tried; the most `max_steps` may be |
| `MAX_WIDTH` | 1000 | Columns; a wider `max_width` counts as this |
| `MAX_COLUMNS` | 250 | Columns of a block diagram's grid, and columns one block spans |
| `MAX_CLASSES` | 200 | Classes a flowchart, a state or a requirement diagram defines (`classDef`), a name defined again counted once |
| `MAX_STYLED_IDS` | 200 | Ids one `classDef`, `class`, `style` or `linkStyle` statement lists |
| `MAX_DECLARATIONS` | 100 | Declarations of one style |
| `MAX_NODE_CLASSES` | 50 | Classes one node is given (`class`, `:::`), a class given twice counted twice |
| `MAX_URL_BYTES` | 2048 | Bytes of the URL one `click` links to, vt-canvas's `MAX_URL_LENGTH`; checked before it is read |

- `TooLarge` names the one of `MAX_AREA` and `MAX_CELLS` it is over.
- A state diagram counts towards `MAX_NODES` the nodes mermaid's renderer gets: start and end dots, notes, their groups and concurrent regions included, and each composite state's opening while it is read.
  It counts towards `MAX_EDGES` its transitions and the links of its notes.
- A class diagram counts its classes, lollipops, notes and namespaces against `MAX_NODES`, its relations and the links of notes to classes against `MAX_EDGES`.
- An ER diagram counts its entities and subgraphs against `MAX_NODES`, its relationships against `MAX_EDGES`.
- A block diagram counts against `MAX_NODES` each block mermaid's db makes, composites and each column of a `space:<n>` included, so nesting is bounded too; its edges against `MAX_EDGES`.
- An architecture diagram counts its groups, services and junctions together against `MAX_NODES`, so groups nest at most that deep; its edges against `MAX_EDGES`.
- A requirement diagram counts its requirements and elements together against `MAX_NODES`, its relations against `MAX_EDGES`.
- The parser counts nodes and edges as it reads them, an `&` group's edges before it makes them, and stops at the first over a limit.
  The count an error carries is where reading stopped: a lower bound of what the source holds.

The limits bound the layout before it runs:

- At most 200 blocks on 200 ranks, a layer for each rank and one for the labels after it, and a place on each layer for each of 150 links: 60000 places at most.
- Ordering sweeps them 24 times at most from each of its two first orders, placing 16.
- The library has no clock: the step budget bounds the work instead, the same on every machine.
- The corpus's drawings take at most 556000 steps at 20 to 1000 columns, `elk-legacy-preset-regression` at 100; the inputs built at the limits take 3.3 million at most at 1000 columns, and `fuzzed-subgraphs` all 6 million, drawn after 4 million and the rest given to a second routing for its lost labels.
- An input spending the whole budget is refused after about 0.5 s, as `fuzzed-subgraphs` is at 80 columns.
- `wasm/` sets `max_steps` to 800000, over every drawing of the corpus: a test there draws the corpus at 40 to 160 columns within it.
  A step is no fixed time: a call spending them all takes 0.15 to 0.35 s under Node.

## Step 1: prepare the text and find the kind

- `source` holds what every kind shares before its own parser: mermaid's preparation of the text, its entities, the YAML of `@{ … }` blocks, and the word a source opens with once the front matter, directives and comment lines are left out.
- `source::grid` refuses, for every kind, a front matter or a directive whose `grid.placements` give a `row` or a `column` that is not a whole number, as mermaid does; no other setting is checked.
- `kind` holds one table of every header mermaid knows, each a prefix of that word, with the kind it names:
  - a graph kind gives the function reading the prepared text into the graph drawn, which `graph` lays out, routes and draws;
  - a block diagram gives the function reading it into a graph and the way its blocks are placed (`graph::Placed`), which `graph` routes and draws;
  - a sequence diagram, a mindmap, a user journey, a timeline, a git graph and a gantt chart draw their own way;
  - a kind mermaid knows but not drawn here has none.
- `render` checks the length, prepares the text once, looks the header up and hands the prepared text to that kind.
- A kind mermaid knows but not drawn here is `Error::Unsupported`, quoting the source's first word, at most 32 ASCII letters, digits and `-`.
- Every graph kind's parser reads within one `graph::Limits`, and `graph::measured` measures any of them.

## Step 2: parse as mermaid does

Each parser is mermaid 12.4.1's own, rewritten by hand, so a diagram means here what it means to mermaid.
They share one shape, after the shared preparation:

| Part | Does |
|---|---|
| `lexer` | Applies the rules of the kind's `.jison` grammar in their order, the first that matches winning, each start condition a state on the stack of `source::jison`; its keywords come from `source::lexer`, `exact` or `ignoring_case` as the grammar is case-sensitive or not |
| `grammar` | Reads the tokens top-down, accepting what mermaid's LALR parser accepts, and calls the db in the order its actions do |
| `db` | Does what the kind's `*Db.ts` does with each statement |
| `agreement` | The kind's meaning as lines, ours and the [oracle](oracle/README.md)'s, for `crate::agreement` to compare on every corpus input of the kind |

- Architecture diagrams and git graphs are read by a Langium grammar instead: its lexer has no start conditions, and its parser reads ahead (LL), as `grammar` does.
  The terminals every Langium grammar imports from `common.langium` (strings, `title` and accessibility captions, blanks and comments) and their value converters are in `source::lexer::langium`.
  So are the line ends a Langium `grammar` finishes each statement on, which an error names as such.
- Every grammar but gantt and timeline, which take their tokens one by one from an iterator, reads its tokens with the cursor in `source::cursor`: it peeks, takes and expects tokens, and names the token it did not expect as each kind's `TokenKind` says.
  A copy of the cursor marks a place: put it back to read again, or call `since` for the text read after it.
- Every pattern runs in one pass over the text: no regex, no backtracking on the source.
  A rule looking past the token at hand reads what it looks for from an index built once, or keeps the end it found for the tokens after it, so a run of 64 KiB of any mark is read in linear time; `limits`' `hostile_mark` times the marks that were not.
  A line naming a `direction` is one token from anywhere on it before that name, whatever else it holds: `source::direction` finds those names once for flowcharts, class, state, ER and requirement diagrams.
- Nesting (blocks, composite states) is a stack, so it never deepens the call stack.

A test in `src/agreement.rs` fails until a new kind has its agreement test, its step count, its fuzz target and its entries in both benches.
The scoreboard's `Kind` is an enum the compiler follows.

`agreement` checks two levels on the corpus, and every case agrees today:

| Kind | Level A: accepts and refuses as mermaid | Level B: same meaning, on the inputs mermaid accepts |
|---|--:|--:|
| Flowchart | 1370 | 1344: nodes, edges, labels and subgraphs |
| Sequence | 394 | 386: participants, messages and boxes |
| State | 287 | 284: nodes (id, shape, label, descriptions, parent, direction, note side) and edges (ends, label, head) |
| Class | 381 | 324: classes, members, namespaces, relations and notes |
| ER | 323 | 320: entities, attributes, relationships and subgraphs |
| Block | 121 | 121: blocks (id, label, shape, width, columns, directions, nesting) and edges (ends, label, heads, stroke) |
| Architecture | 58 | 50: groups, services, junctions (id, icon, title, group), edges (each end's side, arrow and `{group}`, title) and alignments |
| Requirement | 190 | 189: direction, requirements (name, type, id, text, risk, verification), elements (name, type, document) and relations (type, ends) |
| Mindmap | 95 | 93: topics in order (id, text, shape, parent, icon, class) |
| Journey | 24 | 24: title, sections in order, and tasks (section, name, score, actors) |
| Timeline | 55 | 55: direction, title, sections, and periods (section, text, events) |
| Git graph | 258 | 234: direction, title, branches in order, and commits (id, written message, branch, parents, type, tags) |
| Gantt | 75 | 75: title, axis format, tick interval, weekday, sections, and tasks (id, name, section, start, end, end drawn, tags) |

### Flowchart parser

- `prepare` does to the text what mermaid does before its lexer: the steps every kind shares, from `source` (line ends, the front matter, `%%{…}%%` directives, comment lines, entities marked), then the space after a `}`.
- `lexer` follows `flow.jison`.
- `grammar` reads a `@{ … }` block right after its node or after blanks on the same line.
- `db` follows `flowDb.ts`:
  - a node is created the first time it is named, and `@{ … }` blocks set its shape and label;
  - a link (`link`) becomes edges between every node on either side;
  - a subgraph keeps only the nodes no earlier subgraph holds;
  - a repeated id merges;
  - an unknown shape or a `linkStyle` past the last edge is refused;
  - on `layout: grid`, a node or a subgraph whose last `row` or `column` is not a whole number is refused;
  - a `click` linking to a URL links each node it lists, named before it, as `setLink` does, and a later one replaces it; a `click` running a callback is left out, as mermaid runs none at its default security level, `strict`;
  - a `classDef`, `style` or `linkStyle` reads its styles once, as the text they are written in, however many ids it lists: a class defined again, or a node styled again, takes the new declarations over its earlier ones, each found through an index.
- The lexer keeps the end of the spaces or dots a link's rules look past, and of the characters a link id holds, for the tokens after it.
- On the corpus of mermaid 12.3.0, mermaid-rs-renderer's parser, which this one replaces, accepts and refuses 908 of the 946 as mermaid does, and reads the same nodes, edges and labels in 814, even through the pre-parse shim it needed.

### Sequence parser

- `lexer` follows `sequenceDiagram.jison`, case-insensitive.
  The actor rule's lookahead (a name stops before anything that starts an arrow, `-x`, `--`, `()`…) and the `ID` rules' (a name runs to the last place followed by only spaces before a line end, a `;` or a `#`) are each one pass over the text.
- `grammar` keeps the blocks open at a point on a stack, and flattens each statement into what jison's actions hand the db.
- `db` does what `sequenceDb.ts` does once the whole source parsed:
  - a participant is added the first time a statement names it;
  - a later `participant` sets its alias and type again in its first place;
  - an `@{ … }` block's `type` and `alias` count;
  - a box keeps its participants and names itself after its first word unless that word is a CSS colour (`colour`), which it keeps as its colour;
  - the last `title` counts, and an empty one draws none;
  - a participant in two boxes, a `create` of one already there, a message after `create` or `destroy` that does not involve it, and a deactivation of one not active are refused.
- `arrow` says how mermaid writes each arrow, its name in the db, and what its ends are drawn with.
- mermaid-rs-renderer's parser accepts and refuses 79% of them as mermaid does.
- Tried against mermaid itself on 50000 inputs mutated from the corpus, it differs only where mermaid's YAML reader does: front matters it refuses, which no parser here reads, and `@{ … }` blocks running over several lines.

### State parser

- `lexer` follows `stateDiagram.jison`, case-insensitive.
  The rules looking past the token at hand (a `<<fork>>` later on the line, a `{` after two words) read an index of the text built once, so a long line is never scanned again for each token on it.
  A note's text up to `end note` is one pass, each run of spaces before a line read once.
- `grammar` builds the document mermaid's actions build; each composite state's opening counts towards `MAX_NODES`.
  It keeps the `classDef`, `class`, `:::` and `style` statements apart (`Styling`), as no statement of a document reads them; each still makes a concurrent region of its own.
  A `classDef` or a `style` reads its styles once, however many states it lists.
- `db` does what `stateDb.ts` hands mermaid's renderer:
  - `docTranslator` names each `[*]` after the document holding it, `_start` where it leads and `_end` where it is led to;
  - it splits a composite state's body at its dividers into regions, the statements after the last a region of its own unless the body ends with a divider;
  - `dataFetcher` walks the documents into nodes and edges, a node made the first time a statement names it and changed by each later one: its descriptions (a state described twice draws them as lines under its label), whether it is a group, its parent where its last naming statement gives one it does not hold itself;
  - a note becomes a group of its own holding the note, and a link without a head to its state;
  - a composite state with more than its label is refused.
- Nodes, note groups included, count towards `MAX_NODES` and edges towards `MAX_EDGES` as they are made, each found through an index, so a statement costs at most a walk up its parents, one array read each.

### Class parser

- `lexer` follows `classDiagram.jison`, so a keyword inside a generic type or backquotes is still a keyword.
- `db` does what `classDb.ts` does:
  - a class is added the first time a relation, a `class` statement or a member names it, its generic type read from its name;
  - a class named alone adds nothing;
  - an end written `()` facing no other end is a lollipop;
  - a namespace's dotted name makes its parents;
  - an annotation on a class not there yet, and a method with no `(` after its name, are refused as mermaid fails on them.
- `member` reads an attribute or a method as `ClassMember` does: the method's pattern is one pass over the text.

### ER parser

- `lexer` follows `erDiagram.jison`, case-insensitive, so `one`, `many` or `to` naming an entity is a cardinality or a line, and `1` a cardinality before a name or a line.
  A type with tildes runs to the last tilde of its line, found once for every token on it.
- `grammar` lets statements share a line, and a subgraph hands its document's names and directions to the db once it ends.
- `db` does what `erDb.ts` does:
  - an entity is added the first time a statement names it, named `entity-<name>-<place>`;
  - an alias given later counts while it has none;
  - a relationship's end named like a subgraph closed before is that subgraph;
  - a subgraph holds each name its document hands it once, but those a subgraph closed before holds.

### Block parser

- `lexer` follows `block.jison`, case-sensitive: spaces and line ends are skipped alike, so statements need no separator.
  An `x` or an `o` before a line is read as an id, as is `~~~`; a token the grammar has no place for (`accTitle`, `linkStyle`, a markdown string) is refused where it is read.
- `grammar` keeps the composites open on a stack, refuses an empty one, and hands the db flat statements, `Open` and `Close` around a composite's.
  A link after a link (`a --> b --> c`) is refused: mermaid keeps only the last one, from a block without an id.
- `db` does what `blockDB.ts`'s `populateBlockDatabase` does:
  - a block is added the first time it is named, its label its id unless given; a later naming changes its shape unless plain, and its label unless that is its id;
  - a composite named like a block before only turns that block into an empty composite, its own blocks made but not shown;
  - `space:<n>` is n blocks, `id-<k>-0` to `id-<k>-<n-1>`, `id-<k>` counting composites without a name and spaces in the order they are read;
  - a link's heads and stroke are read from its last part, so `<-- "a" -->` has no head at the start;
  - a `class` naming a block not made yet makes one outside the hierarchy, so the block named later never shows;
  - a `style` naming no block made before it is refused, as mermaid's db fails on it.
- A width mermaid leaves unset (a block in a link, a composite without a name, a space) is 1, as its layout reads it; `columns auto` and none are both none.

### Architecture parser

- `lexer` follows the token types Langium builds from `architecture.langium`, in their order, the first that matches winning.
  A keyword followed by more of an id is that id (`rowspan`), but a side letter is a side even at the start of an id: `Bus` is the side `B`, then the id `us`, which the grammar refuses.
  `title`, `accTitle` and `accDescr` are one kind of token, as the grammar takes them alike.
  The grammar keeps the text of the last `title`, trimmed and each run of two blanks or more made one space, as mermaid's value converter does; the captions it leaves out.
- `grammar` ends each statement at a line end or the end of the text, and converts values as mermaid's value converter does: an icon without its parentheses, a title without its brackets, spaces and quotes, a service's quoted icon text with its escapes replaced.
  It keeps each kind of statement apart, in the order written, as Langium's syntax tree does.
- `db` does what `architectureDb.ts` does, applying groups first, then services, junctions, edges and alignments, as `populateDb` does:
  - an id is declared once, whatever it names;
  - only a group holds a group, a service or a junction, so a node may sit in a group declared after it, but a group's parent comes before it;
  - an edge joins two services or junctions: an end naming a group is refused, as mermaid's db fails reading it;
  - a `{group}` end is refused on an edge whose ends are both in one group;
  - an alignment names services or junctions, each once.

### Requirement parser

- `lexer` follows `requirementDiagram.jison`, case-insensitive; a keyword ends at a word boundary, so `test` is a way to verify and `test_req` a name.
  A blank skips every line end after it, so a space after a `{` or a `risk: low` hides the line end the grammar needs there, and the diagram is refused.
  One `%` opens a comment, and a styling statement ends at its line end without a token for it.
- `grammar` reads the statements in the order written, several on a line if need be, a line end needed only after the header, a `{` and each field.
  Of a field written twice in a body the first counts, as mermaid builds a body from its last field.
  `title` is a token no rule takes, so only the front matter titles a diagram.
- `db` does what `requirementDb.ts` does:
  - the first requirement and the first element of a name count, and one of each may share a name;
  - a relation is kept whether or not its ends are there;
  - a `class`, a `:::` or a `style` changes only what is there already, a requirement before an element, and a `style` stops at the first name nothing has.
- The oracle holds no title: the front matter's is no part of the grammar, as mermaid hands it to the db only when it renders.
- Tried against mermaid itself on 30000 inputs mutated from the corpus, it accepts, refuses and reads every one alike.

### Mindmap parser

- A topic is what mermaid's grammar calls a node.
- `lexer` follows `mindmap.jison`, case-insensitive.
  Line ends and indents are tokens, and a mark counts only where a token starts: `a:::b` and `a %% b` are texts, while a line starting with the word `mindmap` is refused.
  Blank lines are one token, up to the last line end.
  A quote counts only where the text of an outline starts, `` "` `` opening a Markdown string; any mark closes any outline.
- `grammar` reads statements, each ended by a line end, blank lines or the end of the text.
  Blank lines are a statement too where one may start, and nothing ends it, so a topic after a blank line under the header is refused, as mermaid does.
- `db` does what `mindmapDb.ts` does:
  - a topic goes under the last one written less indented, a tab counting as one space, so one indented between two levels is the deeper one's sibling;
  - a topic no more indented than the root is a second root, refused, as is an icon or a class before any topic;
  - an `::icon(…)` and a `:::` go to the last topic written, the last of each counting.
- The topics it may still put one under are a stack, so a topic is placed in constant time over the whole source, where mermaid looks back through all of them.
- Tried against mermaid itself on 39983 inputs mutated from the corpus, it differs only on the 2337 whose front matter mermaid refuses to read, and in the text of 113 with an unclosed tag, which mermaid's sanitizer cuts there.

### Journey parser

- `lexer` follows `journey.jison`, case-insensitive; every character is read by some rule, so the lexer never fails.
  A task's name runs to its first `:`, and its data from there to a `#`, a `;` or a line end; a `;` is no token the grammar takes, so a line ending in one is refused.
  `journey` is the header wherever a token starts, so a task named `Journey home` is refused, as mermaid does.
  A `%` not before a brace starts a comment where a token starts, `%%{` included once no directive is left.
- `grammar` takes the header, then titles, sections and tasks, each a name with its data; accessibility statements are read and left out.
- `db` does what `journeyDb.js` does:
  - a task belongs to the last section written before it, none before the first;
  - its data is a score, then actors between commas after a `:`; what follows another `:` is left out;
  - the last `title` counts.
- `score` reads a score as JavaScript's `Number` does, which mermaid calls on it: nothing is 0, `3.5`, `-2`, `0x4` and `Infinity` are numbers, and any other text, such as an actor's name written without a score, is NaN, which mermaid accepts.
  The text written is kept too, as the drawing shows it.
- Tried against mermaid itself on 79989 inputs mutated from the corpus, it differs only on the 10591 whose front matter mermaid's YAML reader refuses, in the title of 30 with an unclosed `<script>`, which mermaid's sanitizer cuts there, and on one with a U+2028 before a comment line, which the shared preparation does not take for a line start.

### Timeline parser

- `lexer` follows `timeline.jison`, case-insensitive; every character is read by some rule, so the lexer never fails.
  A period runs to a `#`, a `:` or a line end, its spaces kept; an event runs from `: ` to a line end or a colon followed by a space, so `a:b` stays one event.
  The space after `title`, `section` or an event's `:` may be a line end, so the text starts on the next line, as mermaid reads it.
- `grammar` takes the header, then one token per statement, and hands the db the title, sections, periods and events in the order written; accessibility statements are read and left out.
  An unclosed `accDescr {` is refused at the end of the text: mermaid's lexer gives no `EOF` inside it.
- `db` does what `timelineDb.js` does:
  - a period belongs to the last section written before it, none before the first;
  - an event goes to the last period written, and one before any period is refused, as mermaid's db fails on it;
  - the last `title` counts.
- Tried against mermaid itself on 18919 inputs mutated from the corpus, it differs only on the 741 whose front matter mermaid's YAML reader refuses.

### Git graph parser

- `lexer` follows the token types Langium builds from `gitGraph.langium`: keywords longest first, then the terminals in their order, the first that matches winning.
  A keyword not ending in `:` followed by more of a branch name is that name (`commits`); `gitGraph` is a keyword only before a space, a comment or the end of the text.
  `title` comes before any branch name, so `titled` is a caption then `d`; a number gives a digit back rather than stand before a dot, so `12.5` is `1` then `2.5`.
  Spaces, comments, leftover directives and YAML blocks are skipped, the last two with the line end after them.
  Once a `%%{` finds no `}%%` closing it, no later one can, so the text is searched in vain for a closer at most once.
- `grammar` takes the header (`gitGraph`, `gitGraph:` or `gitGraph LR:`), then statements ending at a line end, the first possibly on the header's line.
  An option given twice keeps the last, tags add up, and a commit's bare string is its message; `order:` saturates past `u64::MAX`.
- `db` does what `gitGraphAst.ts` does, raising its errors in its order:
  - a commit follows the head of the branch checked out, a merge both heads, and a cherry-pick that head and its source;
  - commits refer to each other by id, so a commit taking an id written before replaces that commit, for every commit after it too;
  - a cherry-pick without tags is tagged `cherry-pick:<id>`, with `|parent:<parent>` for a merge;
  - an id mermaid makes up holds random digits, and the message it makes up for a merge or a cherry-pick repeats names: both are drawn nowhere, so they are none here;
  - branches are drawn by `order:`, then as made, `main` first at 0.
- The main branch takes the name and the order `mainBranchName` and `mainBranchOrder` set in the front matter or a directive, `main` at 0 otherwise.
  The last setting written counts, a key only where a key can stand, so a description mentioning one is not read.

### Gantt parser

- `lexer` follows `gantt.jison`, case-insensitive; every character is read by some rule, so the lexer never fails.
  A task's name runs to a `:` or a line end and its data from the `:` to a `#`, a `;` or a line end, so statements need no line end between them.
  A setting's value runs to a `#`, a `;` or a line end, `todayMarker`'s past a `#`; a title and a section run to the line end.
  A comment starts at `%%`, at a `%` after any character but `}`, a line end included, or at a `%` alone, which takes the line ends after it.
  `click` reads its ids, then `href "…"` and `call f(…)` in either order.
- `grammar` takes the header, then statements in the order written; accessibility and `click` statements are read and left out.
  `topAxis` is refused, as mermaid 12.4.1's grammar calls a db function that does not exist; a date opening a statement, `accDescription` and a `:` with no data are tokens no rule takes.
- `db` does what `ganttDb.js` does:
  - the last `dateFormat`, and every `inclusiveEndDates`, `excludes`, `includes` and `weekend`, count for every task, wherever written;
  - `excludes` and `includes` add their words, lowercased and split at spaces and commas, each once; `todayMarker` is read and left out;
  - a task's data opens with its tags in any order, then holds its end alone, its start and end, or its id, start and end; a task without an id is `task<n>`, counting those without one;
  - tags alone, more than 3 fields, or a first task with its end alone are refused, as mermaid fails on them.
- `schedule` works the dates out as `getTasks` does, in up to 11 passes over the tasks, each task taking the dates known when the pass reaches it, so a task may start after one written later:
  - a start is a number of milliseconds under `dateFormat x` or `X`, whatever the unit, the latest end of the tasks `after` names, a date as `dateFormat` writes it, or else as `new Date` reads it;
  - an end is the earliest start of the tasks `until` names, a date as `dateFormat` writes it (a day later under `inclusiveEndDates`), or a duration after the start; any other text ends the task where it starts;
  - excluded days push an end not written `YYYY-MM-DD`;
  - a task named but not dated yet compares as JavaScript compares `undefined`, so `after a b` takes `a`'s end while `b` has none;
  - `after` or `until` naming no task is refused, where mermaid takes today, as is a start neither `dateFormat` nor `new Date` reads, and a task still without dates after the last pass.
- mermaid works the dates out only once it draws, so `agreement` counts a source mermaid parses as refused when `getTasks` fails on it.
  The oracle runs in UTC with a clock stopped at 1970-01-01, the date `date_format` fills in, so a date a `dateFormat` leaves out reads alike.
- Tried against mermaid itself on 20000 inputs mutated from the corpus, each read by a fresh mermaid, it differs only where `after` or `until` names no task, and where mermaid's YAML reader refuses a front matter.

### Gantt dates

mermaid's gantt reads dates with dayjs and labels its axis with d3, both in local time; its oracle runs under `TZ=UTC`, so `gantt::time` works in UTC and needs no time zone.

- `date` holds a moment as milliseconds since 1970 UTC, with the calendar arithmetic written in the crate, so no date crate is needed.
  A moment stays within the years -10000 to 10000; arithmetic past them is `Error::Invalid`, never an overflow.
- `Time::ceil` finds the first start of a unit at a moment or after, a week starting on the `weekday` set, and `Time::later` steps by units from it, for the axis's ticks.
- A duration is read as mermaid's `parseDuration` reads it (`3d`, `1.5h`, `2w`, `1M`, `1y`, `250ms`) and added as dayjs's `add` adds it: days and weeks rounded to whole days, months and years cut to whole ones and kept within a shorter month, smaller units cut to the millisecond.
- `date_text` reads what mermaid hands `new Date(text)`, as V8 reads it under `TZ=UTC`: an ISO date with its time and offset, else V8's free form, such as `2019-09-1`, `9/1/2019 2:30 PM` or `Sep 1, 2019 10:00 GMT+2`.
  So a mistyped year is a date, as in mermaid: `202-12-01` is in the year 202.
  Text is cut into tokens once and read left to right, the free form taking over where the ISO reading stops.
  Tried against Node on 1.4 million mutated strings, it differs only where an offset's hours overflow 32 bits.
- `axis_format` writes a tick's label as d3's `timeFormat` writes it, with `%Y %y %m %d %e %H %I %M %S %L %p %a %A %b %B %j %s %Q %%` and the pad modifiers `-`, `_` and `0`.
  Another d3 directive is written as the source writes it, and a `%` before a character d3 does not know is left out, as d3 leaves it.
- `date_format` reads a date as `dayjs(text, dateFormat, true)` reads it and writes one as dayjs's `format` writes it, with the `customParseFormat` and `advancedFormat` tokens.
  A date reads only when writing it gives the text back, as dayjs's strict mode checks, and no text reads as none; a date the format leaves out is 1970-01-01, where dayjs takes today's.
  A `dateFormat` holding a dayjs token not ported (`Q`, `w`, `W`, `z`, `Z`, `k`, `L`, `l`, a lone `Y`) is `Error::Invalid`.
- `excludes` walks a task's days one at a time, as mermaid's `checkTaskDates` does, each excluded day (`weekends` from the `weekend` day, a weekday named, a date written as `dateFormat` or `YYYY-MM-DD`, unless `includes` keeps it) pushing its end a day later.
  Days no word can name are passed over at once, each still counted as a step: from 366 days left, up to the next day skipped in the year, found once for each of the 14 kinds of year, by its first weekday and its length.
  A year a word may name, by its number or by its seconds since 1970 under `X` or `x`, is looked up day by day, as is a shorter walk.
  Each day walked is a step of `max_steps` (`TooComplex`), and an end pushed over 10000 days is `Error::Invalid`, as mermaid throws there.

### Gantt axis

`gantt::axis` places moments on the columns and picks the ticks under the bars.

- `Scale` lays the span, from the earliest start to the latest end, `vert` markers included, as mermaid's time scale does, over the columns given, to an eighth of a column; a bar fills an eighth at least.
- Ticks follow d3's intervals, from 1 millisecond to 1 month, then years, with 2 weeks added between a week and a month: the finest with two ticks in the span whose labels fit 2 columns apart and say something new, as a tick a day labelled with the year alone does not.
  A `tickInterval` is tried first, then the intervals coarser than it, then any.
- When no two ticks fit as `axisFormat` writes them, such as `%m-%d` over centuries, they are labelled with the whole date, or the time in a span under 2 days.
- A day every 2 starts again each month and a month every 3 each year, as d3's `every` does; weeks start on the `weekday` set.
- An interval with more than twice the ticks the width holds is given up at once, as is one walking 64 of its units for each tick it may draw, so the work stays within the columns however long the span.
- No interval has two ticks that fit: a lone tick, at the start when none has one.
- Each label is centred under its tick and moved to stay within the drawing.

## Step 3: lay out and draw a graph

Flowcharts, state, class, ER and requirement diagrams are drawn by `graph`, with the same fit ladder.
Each kind's `diagram` first turns mermaid's db into the graph drawn (`graph::diagram`): nodes, groups, edges and invisible links, with their text cut into lines.

| Module | Step |
|---|---|
| `layout` | Nodes and groups to cells, in layers or on a grid as the diagram asks (`Layout`); each group is laid out as one block of its parent, so its nodes stay inside its frame |
| `repeat` | Makes the edges a reader could not tell apart one edge with their count as its label, before anything is laid out |
| `port` | The side and the cell each edge best leaves and joins a block at, and the edges that share a trunk |
| `route` | Each edge as a cheapest right-angled path on the grid: `route/grid` holds what each cell is, `route/search` finds one edge's path, `route/trunk` where edges sharing a way part and meet |
| `edge_label` | Where each edge's label goes |
| `draw` | Cuts the grid to what was drawn and draws it on a `Canvas` |

Block diagrams skip `layout`: `block::layout` places their blocks (see [Block diagrams](#block-diagrams)), and the steps after it are the same.

`graph::shape` sizes and draws a node, its label in the middle however wide it stands; `measure`, built for tests and the `measure` feature only, counts what a drawing does and checks the level C invariants.

### Text

- A node's label breaks at `<br>`, in any case and with spaces before an optional `/`, as mermaid's `lineBreakRegex` reads it, and at the line ends of a quoted or Markdown string.
- It wraps at spaces past 30 columns, or past 20 or 14 when the drawing is too wide; a word of up to 30 columns then keeps its line.
- A longer word is broken after the last of `. / - _ : , = &` in the second half of a line, else at 30 columns; with `LongWords::Cut` it keeps one line cut with `⋯`.
- An edge label or a group title is one line of at most 60 columns, cut with `⋯`; a diagram's title takes lines as wide as the drawing may be, up to 80 columns.
- The parser leaves out the quotes and backticks around a label.
- Emphasis markup is left out and its text drawn bold, italic, struck through or underlined where mermaid shows it so, and drawn as written where mermaid shows it so (see [Emphasis markup](#emphasis-markup)).
- A Font Awesome icon (`fa:fa-car`, `fab:` `fak:` `fal:` `far:` `fas:` alike) in a label that reads tags is drawn as its symbol from `label::icon`, as mermaid's `createText` turns it into an icon in an HTML label.
  An icon without a symbol is left out, as a browser shows mermaid's `<i class="fa fa-…">` without Font Awesome; the spaces around it collapse.
  A symbol is one column with no emoji form, else an emoji always two columns wide.
  Sequence, architecture, journey and timeline labels show icons as written, as mermaid draws them as plain text.
  Class members do too, as they read no tags, though mermaid draws their icons.
- Entities (`#quot;`, `&amp;`) are shown as the character they name.

### Titles

- The front matter's `title`, its own top-level key, stands over every kind mermaid draws it on, in the middle, a row above the drawing; one with nothing under it is drawn alone.
  mermaid sets it before it parses, so a `title` statement wins (`Prepared::drawn_title`).
- `kind` hands it to every kind drawn by `graph` (`Kind::Graph`); a kind drawn its own way asks for it with its statement's title and draws on a `title::Titled` canvas.
  A test in `kind` draws every header with a title, so a new kind that forgets its own fails.
- mermaid 12.4 and 13 draw none over a block or an architecture diagram, so neither does this crate (`Kind::Untitled`), but for an architecture diagram's own `title` statement.
- mermaid 12 leaves the front matter's title out of timelines, and any title out of mindmaps; mermaid 13 draws them, and so does this crate.
- It breaks at `<br>`, then wraps at spaces to the width allowed, 80 columns at most, its markup as written.

### Emphasis markup

What mermaid 12.4 makes of `<b>`, `<strong>`, `<i>`, `<em>`, `<s>`, `<del>`, `<strike>`, `<u>` and `<ins>` (tags) and of `**bold**`, `__bold__`, `*italic*` and `_italic_` (Markdown) in each label, read from its renderers and checked on their SVG:

| Kind | Labels | Tags | Markdown |
|---|---|---|---|
| Every kind | The diagram's title | As written | As written |
| Flowchart | Nodes, edge labels, subgraph titles | Emphasis | Emphasis in a Markdown string only |
| Sequence | Participants, messages, notes | As written | As written |
| State | States, descriptions, transitions, notes | Emphasis | Emphasis |
| State | Composite titles | Emphasis | As written |
| Class | Class labels, notes, relation labels | Emphasis | Emphasis |
| Class | Members | As written | Emphasis |
| Class | Texts at a relation's ends, namespace titles | Emphasis | As written |
| ER | Entities, attributes, roles, subgraph titles | Emphasis | Emphasis |
| Block | Blocks, composite titles, edge labels | Emphasis | As written |
| Architecture | Services, groups, edge titles | As written | Emphasis |
| Requirement | Names, fields | Emphasis | Emphasis |
| Mindmap | Topics | Emphasis | Emphasis |
| Journey | Title, sections, tasks, actors | As written | As written |
| Timeline | Title, sections, periods, events | As written | As written |
| Git graph | Title, branch names, ids, tags | As written | As written |
| Gantt | Title, sections, task names, `vert` names | As written | As written |

- Tags are emphasis where mermaid writes an HTML label, which its sanitizer (DOMPurify) keeps them in; SVG text shows them as written.
  `<s>`, `<del>` and `<strike>` strike their text through and `<u>` and `<ins>` underline it, as a browser draws them.
- Markdown is read by `marked`, through `markdownToHTML` for an HTML label and `markdownToLines` for SVG text.
- Markdown `~~strikethrough~~` stays as written: `markdownToHTML` writes back the source of the `del` token `marked` reads.
  `markdownToLines` drops its text instead; vt-mermaid does not follow it, so a label keeps what it says.
- `markup::Markup` names which of the two a label reads; `Markup::read` leaves them out in one pass, nested or not, and keeps each character's `Mark`: its `Emphasis` and whether it is inside `<code>`, each tag or delimiter run adding the `Mark` of its kind.
- A delimiter run opens or closes by CommonMark's flanking rules, so a `_` inside a word (`snake_case_word`) stays; an unmatched one stays as written.
- `<code>` is read where the tags are and left out without emphasis; its text is marked as code, which mermaid sets in a monospace font.
  Every cell already is, so its text is drawn in `Role::Code` instead, as wide as written, for the caller to set apart, with the label's colours and its emphasis.
- A tag left open goes on to the end of the label and a closing tag with none open is left out, as a browser does; any other tag stays as written.
- Emphasis and code go on across a `<br>`.
- `Label::markings` keeps where markup marks each line, emphasized or code, and `Line::write` writes each of `Label::styled_lines` with the role and emphasis of its markings, so each cell's `Run::emphasis` says it is bold, italic, struck through or underlined and its role is `Code` inside `<code>`.
  A space takes the mark of the space it stands for in the source, the first of a run collapsed to one, as a browser keeps the first: the space between two `<code>` tags stays out of their parts, so they are drawn apart.
  A line cut with `⋯` keeps its marks up to the ellipsis, which is plain and in the label's role.
- Every kind writes its labels through `Line::write`, so each kind reading tags draws code; a sequence block's title is written as it stands, without markup, as all sequence text is.
- A compartment (a class's members, an entity's attributes, a state's descriptions) is a `Label` too: `Label::stacked` puts lines one under the other and `Label::beside` an entity's attribute cells side by side, each keeping its emphasis.

### Nodes and groups

- vt-canvas draws each outline (`Canvas::shape`), so every glyph follows the glyph set.
- A node is its label plus a space and the shape's inset on each side.
- A node is a figure (`graph::diagram::Figure`): an outline around its label, a box pointing out of some of its sides, a symbol on one cell (`Canvas::symbol`), a junction on one cell, or a heavy bar across the flow of its group, the last three without their label.
  A pointing box draws a hollow head (`▻`, `▽`…) in the middle of each side it points out of, so it is not read as an edge's arrow; it is at least 5 columns wide, so a head on its top or bottom stands off the corners.
  Every edge joins a symbol's or a junction's cell, from any side, and a bar's cells each way across it.
  A junction is drawn as a dot (`⬤`, `*` in ASCII) on the cell its edges meet at, so it reads apart from two edges crossing (`┼`).
- Compartments: a node may hold lines under its label, each list in a compartment below a rule (`├───┤`), from the left.
  Flowcharts have none; class, ER and requirement diagrams draw their members, attributes and fields so.
  A line past 60 columns, as wide as an edge label gets, is cut with `⋯`.
- A group is framed with its title, a concurrent region without a frame (dashed lines between regions), or bare, without a frame or room around, only keeping its blocks together (`graph::diagram::GroupKind`).
- A node a `click` links to a URL (`Node::url`) has every cell of its rectangle linked to it (`Canvas::link`), each `Run` of them carrying it as `url`.
  `source::url::kept` keeps the URL as mermaid does at its default security level, its entities decoded and through `@braintree/sanitize-url`, into a `Url` nothing else makes: a URL running a script (`javascript:`, `data:`, `vbscript:`, however encoded) is none, and the control characters, zero-width spaces and byte order marks it removes are left out, so the URL cannot end the OSC 8 escape a caller writes it in; so are line separators and the marks turning text right to left, so it cannot read as another URL.
  Its length is held to `MAX_URL_BYTES` as the source writes it, mermaid's entities such as `#35;` counted as typed.
  A URL still encoded after 8 decoding passes is none, so the check takes a bounded time.
  A node links to one URL at most, so a drawing never holds more than vt-canvas's 1000 (`MAX_URLS`): a constant assertion keeps `MAX_NODES` under it.
  vt-canvas keeps the links in a layer it makes only for the first link, so a drawing without one costs nothing more.
  State and class diagrams link nodes in mermaid too (`click`, `link`); they are parsed and left out for now.
- Invisible links (`~~~`): the layout ranks their ends as it does an edge's; they are never routed or drawn.

### Styles

A flowchart's `classDef`, `class`, `:::`, `style` and `linkStyle`, and a state or a requirement diagram's `classDef`, `class`, `:::` and `style`, are drawn as mermaid applies them: `style` over the classes, a flowchart's classes over `classDef default`, an edge's `linkStyle` over `linkStyle default`.

| Declaration | Drawn |
|---|---|
| `stroke` | The colour of a node's border, of an edge's line and tips |
| `color` | The colour of a node's or an edge's text |
| `fill` | The colour behind a node's text, inside its border |
| `stroke-width` | Heavy lines (`┏━┓`) from 3px |
| `stroke-dasharray` | Dashed lines (`╌ ╎`) |

A sequence diagram draws a `box`'s frame in its colour, and a `rect`'s frame and the messages inside it in the `rect`'s colour.
Colours are read as `#rgb`, `#rrggbb`, `#rgba`, `#rrggbbaa`, `rgb(…)`, `rgba(…)`, `hsl(…)`, `hsla(…)` and CSS's names.

- A node and an edge each carry the `Style` their kind reads from the source; the layout never reads it, so a style changes no cell's place.
- A class is read once into its `Declarations`, each property its last value; a part's style folds the classes it is given over them in turn (`Classes`), a step for each, so a class given thousands of times costs no more than its name.
- A node with a fill has spaces in it on every cell inside its border, under its label; its outline, rules and heads are in the stroke colour, its text in its colour on the fill, and so are a compartment's rule and a cylinder's lid inside the border.
- A node whose style names a line kind has its border drawn again over the outline in that kind, so a rounded corner stays rounded where the kind has one (dashed), and slants and brackets stay as they are.
- An edge's line and tips are in its stroke colour and line kind, its labels in its colour without a fill.
  A cell edges of different styles share takes none of their colours: each edge is drawn in its line kind without colours, then in its colours from cell to cell, those cells left out.
- A graph kind reads its parts' styles only when `Styles::Drawn` (`Styles::drawn`); with `Styles::Ignored` every part's `Style` is empty, so it is drawn without the colours and lines styles set.
  The statements still count: `style Z …` still makes node `Z`, as mermaid does, and a `linkStyle` past the last edge is still refused.
- A colour's alpha only says whether it shows: a terminal has no backdrop to blend it into.
  A line or text colour under 0.1 does not, and a fill under 0.5 does not, as a faint fill, which barely tints mermaid's node, would draw a solid block.
- A value read as no colour, no width or no dash pattern is dropped, as CSS drops an invalid declaration, so the earlier value stays; `none` and a colour too faint clear it.

### Repeated edges

- Edges a reader could not tell apart are drawn as one line with their count on it, `──×4──►` (`graph::repeat`): the same ends the same way round, line kind, colour, heads and sides, label and texts at the ends, with their emphasis and colour.
  A flowchart's circle and cross ends and its link lengths draw nothing, so they tell no edge apart.
- mermaid keeps every repeat of the kinds drawn as a graph and draws a line for each; mermaid 12 alone drops an architecture diagram's, mermaid 13 draws them.
- The count ends the edge's label, `read ×4`, on its last line, and is the whole label of an edge without a text (`Edge::times` says how many edges it stands for), so the layout keeps its room, but it is drawn as a `Symbol::Times`, `x` in ASCII, and its number, in the role and the colour of its line.
  A label too long is cut before its count, and a loop's wraps again without it.
  A count alone cuts a line going sideways; a line going down or up stays whole, the count right of it, as beside a loop or on the outer side of a pair.
- A count never refuses a drawing: when no counted one is found, the steps left go to one counting only the edges without a text, then to one with a line for each repeat (`repeat::drawn`).

### Layout

A container at a time, the innermost first:

| Step | Does |
|---|---|
| `layout/acyclic` | Turns round the links closing a cycle, the first block the source names staying first |
| `rank` | Gives each block the earliest rank its links allow, then moves a block with more links leaving than arriving next to the nearest block it leads to |
| `order` | Sweeps down and up 24 times at most, each vertex at the average place of its neighbours, then swaps neighbours while that uncrosses links; keeps the order with the fewest crossings. It starts from a walk down the links, then, while links still cross, from the order written, as the sweeps settle on a different order from each; the walk wins a tie |
| `coordinate` | Gives each layer the places closest to what its vertices ask (the middle of their neighbours) that keep their order and their distance; 8 sweeps down and up, then up to 8 passes pulling each layer towards both neighbours; keeps the placement with the straightest links and the best centred blocks |
| `layered` | Runs them and gives every link a dummy on each layer it passes |
| `loops` | Lays the edges from a block back to itself beside it, each with its label, and grows the block to hold them |
| `pairs` | Makes two edges between the same two blocks one link with room for both lines and both labels |
| `inward` | Keeps room right of a frame for the labels of the edges between a group and what it holds |

- Weights: a link from one rank to the next weighs 8, a long link 16 between its dummies and 1 at its ends, a link closing a cycle 1.
  So a chain of blocks is one line, and a long link bends at its ends.
- A link to a node inside a group is in line with the node, not with the middle of the group.
- Labels: a link's label has a layer of its own between two ranks, in line with the block the link leads to: a row going down, the label's columns and one more going sideways.
  The router keeps that room for the edge.
- Gaps when the flow goes down or up: 3 rows between ranks, 4 columns between blocks, 2 between links; 2 and 1 when tight.
- Gaps when it goes sideways: 6 columns between ranks, or a label's columns plus 5, and 1 row between blocks.
- Folded: a rank going down wider than the columns allowed keeps the blocks that fit, with 2 columns for each block leading to the others, which move to a new rank after it.
  They stand where they take the least room, and the edges to them share a trunk through the ranks they pass.
- Folded, each set of blocks joined to each other is laid out apart, then the sets stand side by side while the columns allowed hold them, the next one on a new row 3 rows under; so folding never sends one set's blocks among another's.
- Packed: folded, and neither the links passing a rank nor the labels keep room, so blocks stand closer and edges find their way round them; edges then cross.
- A loop, an edge from a block back to itself, is laid out with its block, which takes its room on its rank: the router never searches a way for it.
  It goes through the side no rank follows, the right one when ranks go down or up and the bottom one when they go sideways, 3 cells from where it leaves to where it comes back.
  Its label stands right of it, wrapped as a node's text is.
  The loops of a block follow one another along that side, and the block grows until each has its two cells, off the rules of its compartments.
  No other edge passes between a block and its loop.
  A block of one cell, an edge naming its sides and a block diagram, whose source places the blocks, leave their loops to the router.
- A pair, two edges alone in joining the same two blocks, at least one with a label, is one link going down or up, 3 cells wide.
  Both lines run straight, a free column between them, each label on the outer side of its own.
  The first line is the edge that goes with the ranks, so the arrow down is on the left and the one back up on the right.
  Each block grows to 5 columns, or 9 when it has other edges, so every line leaves clear of its corners.
  Three edges or more, a flow going sideways, an edge naming its sides and a packed layout have no pair.
- An edge standing for several, going down or up outside a pair, keeps room right of its line for its count.
  It joins both blocks at that line, as a pair does.
- An inward edge joins a group and something the group holds.
  When it has a label, the block of the group keeps columns right of its frame for its line and its label, past the group's loops.
  It then leaves and joins through the right sides, as a loop does.
- A group has 4 columns fewer than its parent.
  Its frame keeps 2 cells around what it holds, or one more than an edge's tips take at one end, so the edge turns before it crosses the frame; it is wide enough for its title.
- The grid keeps 3 empty cells around everything.

### Grid

A diagram whose edges name the side of each end they leave and join (`Edge::sides`) is placed on a grid instead (`layout/grid`), a container at a time, as mermaid's architecture db turns those sides into places:

- Links are a block's edges, then its invisible links naming sides, as an alignment's, which place what its edges leave.
- The block with the most links stands first; each block its links reach goes past the side they name, `R` to `L` one column right, `B` to `T` one row down, `R` to `T` on the diagonal, `R` to `R` beside it.
- Blocks wanting one place spread across the way they came, in the order of their links, round that place, so three services feeding one stand in a row centred over it; a place taken sends a block to the nearest free one.
- A block no link reaches starts again right of all the others.
- Folded, the diagram's own grid, and packed, every group's too, takes fewer columns once wider than allowed: turned a quarter, each link's sides reflected across the diagonal so a row goes down a column and a column across a row; else stacked, a link putting its target beside its source putting it under it instead; else whichever is the narrowest.
  Either way a block no link reaches starts under all the others, and no block widens its line past the longest block on it.
- Blocks a link joins on one column stand where it runs straight, through the middles of the nodes it joins, from the widest block on: a group under a wider group moves so the link between their services runs straight, widening the column if it must.
  Blocks a link joins on one row stand alike.
- Any other block stands in the middle of its column and its row; each column is as wide as what its blocks span, each row as tall.
- Gaps: 8 columns between columns, 4 when tight, 3 rows between rows; a label between two blocks side by side widens their gap to its columns and 4 more.
- A label between two blocks side by side, or one above the other, joined on the sides facing each other, keeps its room in the middle of their gap.

### Ports

- No edge joins a node's side on the row of a compartment's rule.
- An edge leaves and joins a block through the side it names, turned a quarter with the grid it is laid on (`Placement::sides`), else through the side facing the other end, along the flow of the innermost group holding both.
  An edge naming its sides goes through no other.
- A loop naming one side at both ends leaves and comes back through the cells each side of its middle; a side without them, as the 1-cell side of a 3-row box, takes it back through the next side round, clockwise.
- The edges of a side each get a cell, in the order of where they go, 2 cells apart while the side has room, the one going straight on the middle.
- A side without a cell for each, as the 1-cell side of a 3-row node, gives one cell and one trunk to its edges that draw alike; a folded or packed layout does so on every side.
- Edges with a hollow head at a side (inheritance) share one cell, one trunk and one head there whatever the room, as UML draws them; an edge leaving that trunk leaves it past the head.
- Edges arriving at a side next to each other, from different blocks and drawing alike, share one cell and one trunk whatever the room, so they draw one arrow instead of two side by side.
  Edges from one block keep a cell each, so their labels stay on their own lines.
- Edges leaving a side next to each other, to different blocks and drawing alike, share one cell and one trunk when the side has no room to keep a free cell between them, so they leave as one line and part below it.
- An edge going down or up through the room kept for its label joins both blocks under that room, as near its middle as each side has a free cell, so labels side by side each stand on their edge.
  A pair joins both blocks at its two lines, and the other edges of the side make room for it.
  An edge leaving there keeps a free cell from the other edges leaving the side; one it moves past that goes the other way moves to its other side, so the two do not cross.

### Route

Edges between close blocks go first.
Each path is the cheapest on the grid, priced in steps:

| Move | Cost |
|---|--:|
| A step | 1 |
| A bend | 4 |
| Crossing another line | 6 |
| Leaving or joining through another cell of the side than the edge's own, per cell away | 2 |
| Leaving or joining through another side than the one facing the other end, for an edge not naming its sides | 12, plus 1 per cell off its middle |
| Turning on the last cell of an edge without a head there, on top of the bend | 3 |
| Running through the room kept for another edge's label | 3 |
| The same for an edge without a label, which the layout gave a place beside that room | 14 |
| Leaving or joining a trunk where it runs straight | 3 |
| A cell right beside the border of a node the edge does not join, or beside the left or right side of one it joins, running up or down | 2.5 |
| Joining a trunk before the leg it is best joined at, per cell along the trunk up to that leg | 1 |
| Passing behind a frame's title, on top of crossing the frame | 4 |
| With the room of a label held: for its edge, reaching the target or a trunk into it without running through that room, and for another edge, a cell of it | 30 |

- Less than a step tells equal paths apart: where they turn, right after the source.
  An edge sharing its way in and not its way out turns a cell further, after a stub, so edges from blocks side by side meet on one line clear of their borders.
- Trunks: an edge may leave an earlier edge of its trunk between that one's first two turns or up to 2 cells before, and join one between its last two turns or up to 2 cells after.
  It may also join one earlier, where their ways meet, paying for the cells along the trunk up to its last legs, so it never goes out of its way to meet it but no longer runs beside it to meet it there.
  Each edge leaves before any joins, so no line reads as going from one source to another's target; twin edges are one line.
- An edge left without a path goes first on another try, three times at most.
- The rooms of a pair's labels and of the inward edges' are held from the start.
- A label is lost when it found no room, or when it stands only on or beside a line its edge shares with one between other blocks, so it reads as naming both.
  When a lost label has a room kept by the layout, every edge is routed a second time: the rooms of the lost labels are held too, so their edges leave a trunk before the room and join one after it, and the others keep off it.
  The second drawing is kept when it loses fewer labels, and given up once the steps run out; a drawing that loses none is routed once.
- Lines cross only at a right angle, never where one turns or ends, and never run on a node's border or along another line they do not share a trunk with.
  They keep a cell off a node they pass wherever going round costs less, and a free column beside the side of a node they leave or join before running up or down along it.
- Two lines crossing draw `┼` (vt-canvas).
- An arrow sits on the cell next to its block, at either end.
  Its line runs straight through that cell, so the cell behind it always shows a line leading to it: `──┐` over `▼`, never `──▼`.
- As an arrow, longer tips (a class relation's head, a crow's foot) stand on a straight line: an edge runs straight through as many cells next to that end as it has tips, never turning or crossing there, and no later edge crosses them.
  Ranks stand apart by the tips of an edge at both ends and one cell more.
  Tips of two cells or more at one end (crow's feet) keep a line cell beside them before a label or the other end's tips, so the line still shows whether it is dashed.

#### Groups and titles

- A group's title moves along its frame off the column an edge comes straight down through; between two edges close to each other it keeps only a space each side, and when it fits nowhere, the edge passes behind it.
- An edge that ends on a group may join its frame under the title: the arrow stands above it.

### Edge labels

- Edge labels go across the straight run through the room the layout kept; a pair's go beside their lines.
- Else across the longest run that has room, centred, or slid sideways on a vertical run as long as the line stays off the label's first and last cell.
- Else beside the run; else the same anywhere along a run, the nearest to its middle first.
- Else across a vertical run with the line under any of the label's cells.
- A label still without room tries again once every other label is placed, the room kept for others free by then.
  Beside a run, it may now stand past the lines of other edges hugging it, a cell between two of them and a free cell between the last and the label, and beside the cell its arrow is on; else nowhere.
- A repeated edge's count first tries to stand right beside a vertical run or across a horizontal one, then does as a label.
- A label across a horizontal run keeps a line cell on each side, so it never touches a crossing.
- Texts at an edge's ends (a class relation's cardinalities) stand beside the straight run leaving each end, as near the node as there is room.
  Right of a vertical run, else left; above a horizontal run, else below; a cell clear on each side, after every edge label.

## Step 3, sequence diagrams: lay out and draw

| Module | Step |
|---|---|
| `diagram` | Turns the db into what is drawn: participants by their place, with their figure, and events (messages, notes, activations, block borders and dividers) |
| `layout` | Each participant's column (`layout::columns`), then each event on rows of its own, top to bottom |
| `draw` | Lifelines, boxes of participants, block frames, heads, notes, then messages, on a `Canvas` |

### Diagram

- A participant is a box, a stick figure for `actor`, or a cylinder for `database`.
- A box or a cylinder keeps a space on each side of its name, none once the drawing is snug.
- Texts are decoded, and messages numbered as mermaid counts them.
- Each creation is tied to the first message another participant sends it, each destruction to the first message involving it.
- Boxes without participants are left out.

### Columns

- Heads stand 3 spaces apart, or 1 when tight, 5 more where a box of participants starts or ends.
- Then each event asks for room:
  - a message, its label's columns plus 3 between its two lifelines;
  - a note beside a lifeline, its width plus 3 to the next one;
  - a message to itself, its label plus 4 to the right;
  - a block, 2 columns more on each side for each level of block it holds.
- A need spanning several gaps is shared among them, the narrowest spans first.

### Rows

- One empty row between two events.
- A message is its label's lines, then its arrow's row; a message to itself is its label, then a loop of two rows.
- A note is its box; a block's start, divider and end are a row each.
- A participant created later has its head where the message creating it arrives.
- One destroyed has its lifeline end on the message destroying it, with a cross and no foot.

### Drawing

- A label goes centred in the gap next to the sender when it fits there, else centred over the whole span.
- A block's title and its dividers' widen its frame up to the width labels wrap to, and are cut with `⋯` past that.
- Lifelines are light, heavy where the participant is active (`activate`, `+`), from the message that starts it to the one that ends it; they join their heads' borders.
- A message, a block's border or divider and a note pass in front of a lifeline: the lifeline stops there instead of crossing.
- Arrows: solid `─` or dotted `╌`.
  A filled, open or half arrow head draws `►`, an open one (`->`) none, a cross (`-x`) `╳`, and a two-way message has a head at each end.
  A half arrow written head first (`/|-`) points back at the sender.
- Boxes of participants frame their heads, with the box's name, and their feet; block frames are square, notes rounded, and `rect` dashed without a title.
- A box's frame is in its colour, and so is a `rect`'s, with the messages inside it, those of a block in it included: a colour `style` reads (`Style::coloured`).

## Step 3, timelines: lay out and draw

| Module | Step |
|---|---|
| `diagram` | Turns the db into what is drawn: the title, then each section with its periods and their events, texts decoded |
| `layout` | Where each part goes, across or down (`Layout`): the periods' boxes, lines, the axis's head and texts |
| `draw` | The title (`title::Titled`), then the parts, on a `Canvas` |

### Diagram

- Once there are sections, the periods written before the first are left out, as mermaid draws them nowhere; a timeline without sections is one untitled section.
- A period goes under the section it was written in.
  Mermaid matches it by the section's name, so a name written twice draws both sections' periods under each; that is not followed.
- Texts are decoded and drawn as written, mermaid's SVG text, a `<br>` breaking the line.

### Across

- Each period is a column: its text in a rounded box, a line down from the box through the axis, then its events, a row apart, centred under it.
- Every column is as wide as the widest text, wrapped to an equal share of the width, 24 columns at most and 10 at least; columns are 2 apart.
- Every column is also wide enough for each section's title to stand whole over its columns; a title too wide for the width makes the timeline too wide across, so it is drawn down, and is cut to its share only once words are fitted to their lines.
- A section's title starts over its first column, with a rule after it to their end; an empty section takes a column, as mermaid gives it one.
- The axis runs under every box and ends in `►`.

### Down

- Each section's title is on a row of its own, then its periods a row apart, in a gutter at most 20 columns wide, 2 in from the title.
- A line goes from each period across its section's axis, its events right of it one under the other, wrapped to the width left, 10 columns at least.
- Under 20 columns it is too wide.

Period boxes take `Role::Node`, the axis and the lines `Edge`, periods and events `Label`, section titles and their rules `Group`.

## Step 3, mindmaps: lay out and draw

| Module | Step |
|---|---|
| `mindmap::diagram` | Turns the db into the outline drawn: the title, then each topic's text after its icon, decoded, with its parent |
| `outline::layout` | Where each text goes and the lines joining it to its parent (`Layout`) |
| `outline` | The title (`title::Titled`), then lines, then texts over them, on a `Canvas` |

A reader must be able to tell each topic's parent, its place among its siblings, and two topics of one name apart by their paths.
`outline::reader`, built for tests only, reads a drawing back from its rows alone, following each line up cell by cell, and panics on a broken one; every corpus mindmap reads back the same tree at 30 to 120 columns, each text whole.

- The root starts on the first column; each other topic starts on a row of its own under the one written before it, one connector right of its parent.
- A line goes down from under a parent's first column to its last child (`outline::Trunk`), a branch turning to each child (`├──`, `└──`).
  A wrapped text, and the children of a sibling, stand right of it, so it is never broken.
- A text breaks at `<br>` and at its line ends, then wraps at spaces to the width its depth leaves, 80 columns at most.
- An `::icon(…)` is drawn before the text as its symbol from `label::icon` (`fa fa-book`, `mdi mdi-star-outline`, `mdi:fire`), and left out when it has none.
- A topic's shape and class are not drawn: a shape is decoration in mermaid's mindmaps, and a class is styled by the page's CSS, which a source does not hold.

Topics and the title take `Role::Label`, connectors `Edge`.

## Step 3, journeys: lay out and draw

| Module | Step |
|---|---|
| `journey::diagram` | Turns the db into what is drawn: the title, then the sections in order, each with its tasks, their scores as marks and the text these leave to say, and their actors, decoded |
| `journey::marks` | The marks a score is drawn as (`Marks`), their width, and whether they say it whole |
| `journey::layout` | Where each part goes, in a table or stacked (`Layout`): texts and scales |
| `journey::draw` | The title (`title::Titled`), then texts and scales, on a `Canvas` |

A reader must be able to tell each task's section, score and actors, and which of two tasks scores higher at a glance.
`journey::reader`, built for tests only, reads a drawing back from its rows alone; every corpus journey reads back the same at 30 to 120 columns, each text whole.

- A section's name stands over its tasks, set in 2 columns; a blank row parts two sections.
  A section without a name keeps its tasks apart under that row, and one without tasks keeps its name.
- In a table, `Score` and `Actors` head their columns on the first row, beside the first section's name.
  Names and actors take what they need, and share the width when they need more; a name's further lines stand in, so that none reads as another task.
- Stacked, a task's score and actors go on the row under its name.
- Actors wrap between two of them where a line can hold them, so a line that ends in a comma goes on; an actor without a name is left out.
- A score is five marks side by side, `●●●○○`, as mermaid's scale runs to 5: mermaid draws a face for it, no number.
  - A `Symbol::SmallDot` stands for each step reached, a fraction rounded to the nearest and a half up, then a `Symbol::SmallRing` for each other; a `+` follows for a score over the scale.
  - A whole score from 0 to 5 is its marks alone, however written (`0x3`); any other has its text after them, `●●●●○ 3.5`, `●●●●●+ 7`, `○○○○○ -2`, so no two scores look alike.
  - A text that is no number has no marks, only itself, `great`; a score left out is blank, unlike a written 0, though mermaid reads both as 0.
    mermaid 13 draws `-2` as 0, `7` as 5 and `great` as 3.
  - `journey::marks` alone knows how a score is rounded, which ones the marks say whole, and the symbols.
  - `●` and `○` stay within their cell, where `⬤` is nearly two columns wide in many fonts; both are East Asian ambiguous, as box lines are.
- mermaid's colour for each actor and section comes from its theme, not from the source, so none is drawn.

Section names take `Role::Group`, scales `Node`, and every other text `Label`.

## Step 3, git graphs: lay out and draw

| Module | Step |
|---|---|
| `diagram` | Turns the db into what is drawn: the title, the branches in order, then each commit with its links to its parents, its id and its tags, texts decoded |
| `layout` | Where each part goes, across or down (`Layout`): the commits, the links and texts |
| `draw` | The title (`title::Titled`), then links, commits and texts, on a `Canvas` |

### Diagram

- A commit's id is drawn only where the source writes it: mermaid makes the others up from random digits.
  As mermaid, a cherry-pick has none and a merge has one only when written.
- A merge is drawn as the type it names; a tag is drawn in brackets, `[v1.0]`.
- Texts are decoded and drawn as written, mermaid's SVG text.

### Links

- Each link runs along its parent's lane up to the slot before its commit, then across to the commit's lane, then into it.
  No commit stands in that slot, so no link runs over a commit and none needs a search; a link crossing a lane makes `┼`.
- The link from the commit a cherry-pick takes is dashed, drawn under the others so a lane it shares stays solid.

### Across

- A lane per branch in order, its name in a gutter; a branch without commits has its name and no line.
- Commits one per slot, left to right in the order made; a slot is as wide as its commit's widest id or tag, plus 3.
- When cutting is allowed, every id and tag is cut to the most columns that let the slots fit, 4 at least, and branch names to 20.
- A commit's tags stand over it, the last nearest, and its id under it; lanes are a row apart.

### Down

- A lane per branch in order, 3 columns apart; commits one per row, 2 rows apart, upwards for `BT`.
- A branch without commits has its name in brackets on a row of its own from its lane, before the first commit.
- Right of the lanes, on its row, each commit's id, its branch's name in brackets on the first commit of the branch, then its tags, cut to the width left.
- Lanes too wide for the width are too wide.

Commits take `Role::Node` (`⬤`, a merge `◉`, `HIGHLIGHT` `⬥`, `REVERSE` `╳`), links `Edge`, ids and tags `Label`, branch names `Group`.

## Step 3, gantt charts: lay out and draw

| Module | Step |
|---|---|
| `diagram` | Turns the db into what is drawn: the title, the rows, a section's title before its first task, the `vert` markers and how the axis is labelled, texts decoded |
| `axis` | Where each moment falls on the columns (`Scale`), and the ticks whose labels fit |
| `layout` | Where each part goes, the names beside or over the bars (`Layout`): texts, bars and lines |
| `draw` | The title (`title::Titled`), then lines, bars over them, then texts, on a `Canvas` |

### Diagram

- Tasks are drawn in the order written, a section's title on a row of its own before its first task, a line for each `<br>` in it, as mermaid draws it.
  A task before any section has no title over it.
- A `vert` marker takes no row: a dashed line goes down the rows at its start, its name under the axis, on the first row with room for it.
- A bar ends at the end mermaid draws (`renderEndTime`), so excluded days at its end are not drawn.
- A bar is `Role::Critical` when `crit`, else `Done` when `done`, else `Active` when `active`, else `Node`; a critical task's name is bold, so it shows without colour.
- Texts are decoded and drawn as written, mermaid's SVG text.

### Axis

- The bars take every column the names leave, on the scale and with the ticks of [Gantt axis](#gantt-axis), a bar from its start to its end to an eighth of a column (`Canvas::fill_row`).
- A bar starts at the edge, the middle or the last eighth of its cell, the nearest, and fills that cell to its end: `█`, `▐` and `▕` are in every terminal font, the right-aligned blocks between them (`🮇`…`🮋`) in few.
- Labels are written as `axisFormat` says, `%Y-%m-%d` unless set, and `%d` under `dateFormat D`.

### Gutter and stacked

- In a gutter, each name wraps at spaces, 2 columns in from its section's title, its bar beside its first row; the bars start a column after the widest name.
- A section's title has no bar beside it, so it takes the whole width and leaves the gutter as it is.
- Stacked, each name on rows of its own from the left and its bar on the row under it, across the whole width.
- So a name is cut with `⋯` only when one word is wider than its room and `long_words` says to cut it.
- A milestone is a `⬥` in the middle of its span; the axis runs under the rows, `┬` at each tick.

Bars take their state's role, the axis and the markers' lines `Edge`, names, labels and markers' names `Label`, section titles `Group`.

## How each graph kind is drawn

### Flowcharts

- `flowchart::shape` maps mermaid's shape names to vt-canvas shapes.
  A shape a node's brackets or its `@{ shape: … }` block names maps to the closest one; `doc`, `flag` or any name without a close match is a rectangle.
- `((text))` is a circle, `(((text)))` a double circle; only a pointed head draws an arrow.
- A node named like a subgraph is that subgraph, as mermaid merges them.
- A subgraph whose id an edge names inside another subgraph moves into it, as mermaid draws it.
- A node's style is `classDef default`, then each of its classes (`class`, `:::`) in turn, then its own `style`, a later declaration of a property winning, as mermaid compiles them; an edge's is `linkStyle default`, then its own `linkStyle`.

### State diagrams

- A state is a rectangle, its descriptions under its label below a rule (a compartment, `Node::compartments`), as mermaid draws them.
- A state's style is each class `class` and `:::` give it in turn, then its own `style`; a class given a state no statement names makes none.
  The state grammar refuses `classDef default`, as mermaid's does.
- A start is a dot `⬤`, an end a ringed dot `◉`, a choice a diamond `⬥`, each on one cell.
  `●` and `◇` would be East Asian ambiguous; `⬤ ◉ ⬥` are one column wide everywhere.
- A fork or a join is a heavy bar with a cell for each edge of its busier side, two apart, five cells at the least.
- A composite state is a frame with its title, flowing its own `direction`, top-down when it has none, as mermaid lays it out; a transition naming it ends on its frame.
- Transitions point at their target; their labels are one line of at most 60 columns.
- Concurrent regions follow one another along their composite state's flow, linked unseen in turn, each a group without a frame (`GroupKind::Region`).
  A dashed line runs across the frame in the middle of the gap between two of them, meeting its sides (`├╌╌┤`); edges cross it only at a right angle.
- A note is rounded, beside its state: the state and its notes stand in a group without a frame or room around it (`GroupKind::Bare`), flowing right.
  The note is linked to its state by a dashed line without a head, on the left for `left of`.
  When the drawing is too wide, the ladder turns that group upright and the note goes under its state.

### Class diagrams

- A class is a box: its first annotation as `«interface»` over its name and generic type (`Square<Shape>`), centred, then its attributes, then its methods.
  Each list is in a compartment under a rule when it has any, from the left, as mermaid shows them: visibility, name, a method's parameters and ` : ` return type, `~T~` as `<T>`.
  The classifier `$` or `*` is kept at the end, as no cell is underlined or italic.
- A namespace is a group framed with its label, a lollipop a stadium with its name, a note a rounded box linked to its class by a dashed line without heads.
- A relation is an edge, dashed when written `..`, from its first class to its second, so the first ranks above.
  Its label goes on it as a flowchart edge's, and the texts in quotes at its ends stand beside each end.
- Edges with a hollow head at one side of a class share it, so a parent's children hang from one `△` on one trunk.
- Heads stand on the cell next to the class, the line straight through it; none is East Asian ambiguous:

  | Written | Means | Drawn (ASCII) |
  |---|---|---|
  | `<\|`, `\|>` | inheritance, realization when dotted | `△ ▻ ▽ ◅` (`^ > v <`) pointing at the parent |
  | `*` | composition | `⬥` (`#`) |
  | `o` | aggregation | `⬦` (`o`) |
  | `<`, `>` | dependency, association | `▲ ► ▼ ◄` (`^ > v <`), the flowchart arrow |
  | `()` | lollipop | `o` |

### ER diagrams

- An entity is a table: its alias, else its name, centred, over one row per attribute.
  Its type, name, keys (`PK,FK`) and comment each stand in a column as wide as its widest cell, two spaces apart; a column no attribute fills is left out.
  A comment wraps at spaces onto rows of its own, so a row keeps within 60 columns while the comment keeps 12.
- A subgraph is a group framed with its title, flowing its own `direction`, else its parent's; an entity named like a subgraph is that subgraph, and a relationship may end on it.
- A relationship is an edge from its first entity to its second, solid when identifying (`--`), dashed when not (`..`), its role on it as a flowchart edge's label.
- Crow's feet take two cells next to each entity, the line straight through them and a line cell beside them before a label; none is East Asian ambiguous outside box drawing.
  Drawn with the entity on the right of a line going right; the fork opens onto the entity whichever side it joins (`< > Ʌ V`):

  | Written | Means | Drawn (ASCII) |
  |---|---|---|
  | `\|\|` | exactly one | `┼┼` (`++`) |
  | `\|o`, `o\|` | zero or one | `o┼` (`o+`) |
  | `}\|`, `\|{` | one or more | `┼<` (`+<`) |
  | `}o`, `o{` | zero or more | `o<` (`o<`) |
  | `u` | parent of a generalisation | nothing, as mermaid draws none |

### Block diagrams

- `block::diagram` turns the db into the graph drawn: each block a node, each composite a group framed with its label, if any, flowing down.
  A space is no node, only a cell of the grid left empty.
- A block's shape maps to the closest vt-canvas shape; a block arrow is a pointing box, pointing out of the sides its directions name, `x` left and right, `y` up and down.
- An edge draws an arrow for a point, `╳` for a cross and `o` for a circle at each end; `==` is heavy and `-.-` dashed.
  An edge naming a block not drawn, as one a `class` hid, is left out.
- `block::layout` places each container's blocks as mermaid's `calculateBlockPosition` does: row after row of its `columns`, a block wider than what is left of its row clamped to it.
  Without `columns`, or with `columns 0`, which mermaid fails to draw, they all stand on one row.
- Each column is as wide as the widest block it holds alone, a column holding only spaces as the narrowest block; then each block spanning columns shares what it lacks among them, the narrowest spans first.
  Mermaid makes every column as wide as the widest block; here a narrow column stays narrow, so more fits the width.
- Each row is as tall as its tallest block; a block stands in the middle of its row; a composite fills its cell, its grid grown evenly to fill the frame.
- A block fills the columns it spans, as mermaid's do, but for a circle, a diamond and a block arrow pointing only up or down: they keep their width in the middle of their columns, so they do not read long.
  A block arrow pointing sideways grows along the way it points.
- Gaps: 4 columns between columns, 2 when tight; 3 rows between rows when the diagram has edges, 1 when it has none.
  A frame keeps 2 cells around its grid, 1 when tight, more for an edge's tips, as in a graph; without edges, its grid stands right under its top and over its bottom, as no edge needs a row there to turn in.
- Two blocks side by side joined by a labelled edge stand apart by the label's columns and 3 more, so the label stands on its line; elsewhere `edge_label` finds the label its room.

### Architecture diagrams

- `architecture::diagram` turns the db into the graph drawn on a grid (`Layout::Grid`), every edge naming its sides (`Edge::sides`).
- A service is a box: its icon's name in brackets over its title, else over its id, as mermaid shows the icon over the title.
  An icon's set is left out (`[aws-s3]` for `logos:aws-s3`); a service's icon text stands where its icon would.
- A junction is the cell its edges meet at, without a label.
- A group is a frame titled with its icon's name in brackets and its title, held by its parent.
- An edge is light, an arrow at each end written with one, its title on it as a flowchart edge's label.
- Only the diagram's own `title` statement stands over the drawing (see [Titles](#titles)); a diagram with only a title draws it alone.
  A `{group}` end joins the frame of the group holding its node.
- An alignment is an invisible link from each member to the next (`Invisible::sides`), `align row` from its right side to the next one's left, `align column` from its bottom to the next one's top.
  So it places the members no edge places, and lines them up as an edge does; as hints, they give at most `MAX_EDGES` links, the rest left out.

### Requirement diagrams

- A requirement or an element is a box: its type (`<<Functional Requirement>>`, `<<Element>>`) over its name, centred, then the fields the source sets, each from the left under one rule, wrapped as a node's label.
- mermaid draws one box per name, so an element replaces the requirement it shares its name with; a relation to a name nothing has is left out.
- A relation is an edge from what it leaves to what it reaches, whichever way it is written, its type on it (`<<satisfies>>`).
  `contains` is a solid line from a crossed ring `⊕` (`o`) at what contains, as mermaid draws; any other is dashed and points at its target.
- A box's style is each class `class` and `:::` give it in turn, then its own `style`; mermaid applies them in the order written instead.

## Time

Measured on an Apple M5 in a release build with `cargo bench --bench limits` and `cargo bench --bench corpus`, the fastest of a few runs on a shared machine.
Mindmaps and user journeys were timed while other builds ran, which took the other kinds two to three times as long as written here.
The layout takes microseconds; the grid routing takes nearly all the time, more with every placement tried.
The scoreboard times the corpus again on each full run, in [`docs/comparison.md`](docs/comparison.md#speed).

### The corpus, at 100 columns

| Kind | Inputs | Median | p95 | p99 | Slowest |
|---|--:|--:|--:|--:|--:|
| Flowchart | 1370 | 22 µs | 0.66 ms | 1.3 ms | 37 ms |
| Sequence | 394 | 13 µs | 0.27 ms | 0.42 ms | 0.67 ms |
| State | 287 | 31 µs | 0.18 ms | 0.26 ms | 3.3 ms |
| Class | 381 | 15 µs | 0.24 ms | 0.51 ms | 0.55 ms |
| ER | 323 | 28 µs | 0.16 ms | 0.18 ms | 0.25 ms |
| Block | 121 | 8.5 µs | 23 µs | 49 µs | 0.1 ms |
| Architecture | 58 | 14 µs | 0.24 ms | 2.8 ms | 2.8 ms |
| Requirement | 190 | 31 µs | 0.28 ms | 0.36 ms | 0.38 ms |
| Mindmap | 95 | 11 µs | 0.1 ms | 0.12 ms | 0.12 ms |
| Journey | 24 | 30 µs | 59 µs | 60 µs | 74 µs |
| Timeline | 55 | 16 µs | 35 µs | 60 µs | 85 µs |
| Git graph | 258 | 7.9 µs | 21 µs | 29 µs | 30 µs |
| Gantt | 75 | 18 µs | 53 µs | 54 µs | 67 µs |

The slowest of each:

- Flowchart: `e2e--platform-dev-diagrams-tmp-v12-0-0-faulty-diags-elk-legacy-preset-regression`, packed after every other placement was too wide, and routed again with a stuck edge first.
- Sequence: `e2e--diagrams-sequence-nightly-check-should-render-all-message-types-and-arrow-types-`, 88 messages.
- State: `e2e--diagrams-state-diagram-v2-pr-check-should-render-edge-labels-correctly-with-mult`, nine states with long names and seventeen labelled transitions.
- Class: `e2e--diagrams-class-diagram-nightly-check-dagre-handdrawn-dagre-should-render-a-full-`, fourteen classes with ten relations and two notes; `tests/class/library.mmd` takes 0.23 ms.
- ER: `e2e--diagrams-er-diagram-nightly-check-should-render-relationship-labels-with-line-br`, five entities and labels of up to six lines; `tests/er/shop.mmd` takes 0.16 ms.
- Block: `docs--syntax-block--L12`, two edges out of a composite across an empty row; `tests/block/services.mmd` takes 0.18 ms.
- Architecture: `e2e--diagrams-architecture-pr-check-should-render-with-randomize-true-without-errors`, groups nested four deep, too wide until packed; `tests/architecture/platform.mmd` takes 0.19 ms.
- Requirement: `e2e--diagrams-requirement-nightly-check-a-complex-diagram-with-multiple-requirements-`, five boxes and five relations; `tests/requirement/brakes.mmd` takes 0.14 ms.
- Mindmap: `e2e--diagrams-mindmap-nightly-check-all-shapes-neo-look-redux-theme`, 29 topics; `tests/mindmap/launch.mmd` takes 0.1 ms.
- Journey: `e2e--diagrams-journey-nightly-check-legend-diagram-spacing-long-labels`, eight tasks, one actor wrapped to three lines; `tests/journey/first-renewal.mmd` takes 70 µs.
- Timeline: `e2e--diagrams-timeline-pr-check-12-should-render-timeline-with-proper-vertical-line-l`, eleven periods, too many to stand across 100 columns, so drawn down after two placements; `tests/timeline/releases.mmd` takes 21 µs.
- Git graph: `e2e--diagrams-git-nightly-check-64-should-render-commits-for-more-than-8-branches-ver`, ten lanes down, each branch merged back; `tests/git/release.mmd` takes 19 µs.
- Gantt: `docs--syntax-gantt--L38`, 21 tasks in four sections, weekends excluded; `tests/gantt/plan.mmd` takes 51 µs, its ticks sought over 1000 columns.

### At the limits

| Input | Result | Time |
|---|---|--:|
| 64 KiB of flowchart edges | Refused by the parser at the 201st node, most of it lexing the whole source | 2.4 ms |
| 200 nodes with 150 edges | Drawn | 12 ms |
| 150 edges between 20 nodes | Drawn | 54 ms |
| 51 links passing 98 ranks each, about 5000 places kept for links | Drawn | 8 ms |
| A sideways tree routed on 233000 cells | Drawn | 43 ms |
| 50 participants and 1000 messages, each crossing every lifeline | `TooLarge`, over the canvas's million cells | 7.6 ms |
| The same at 80 columns | Every placement tried, all too wide | 37 ms |
| 499 blocks nested around one message | Too wide | 9 ms |
| 64 KiB of messages | Refused at the message limit | 1.8 ms |
| 200 described states and 150 labelled transitions down a tree, routed twice for its lost labels | Drawn | 90 ms |
| 199 composite states nested around one state | `TooLarge`, over the routing grid's cells | 0.85 ms |
| 64 KiB of transitions | Refused at the 151st edge, most of it reading the whole source | 2.3 ms |
| 200 classes with 150 inheritance relations | Drawn | 64 ms |
| 64 KiB of attributes in one class, a box of 2982 rows | Drawn | 2.4 ms |
| 200 entities with 150 relationships, 245 rows tall | Drawn | 204 ms |
| 200 blocks on 10 columns, 150 edges each to the block under it | Drawn | 0.6 ms |
| The same with each edge going across the grid | `Unroutable` once the gaps between blocks are full | 217 ms |
| 199 composites nested around one block | `TooLarge`, over the routing grid's cells | 0.21 ms |
| 64 KiB of attributes in one entity, a table of nearly 3000 rows | Drawn | 3.3 ms |
| 14 groups of 13 services and 4 junctions, 150 edges | Drawn | 4.8 ms |
| 200 services and 150 edges as a tree, each service with one right of it and one under it | Every placement tried, all too wide at 1000 columns | 6.0 ms |
| 199 groups nested around one service | `TooLarge`, over the routing grid's cells | 0.66 ms |
| 200 requirements with 150 relations from the first ten, routed twice for its lost labels | Drawn | 70 ms |
| 64 KiB of text in one requirement, a box of 2387 rows | Drawn | 3.6 ms |
| 1000 topics of 50 columns, ten deep | Drawn | 8.9 ms |
| 360 topics nested one in the other, 64 KiB of indents | Drawn with short connectors | 2.3 ms |
| The same at 80 columns | Every placement tried, all too wide | 2.5 ms |
| 64 KiB of text in one topic, over 800 rows | Drawn | 8.0 ms |
| 1000 tasks in 100 sections, too wide for a table at 40 columns | Drawn stacked | 7.4 ms |
| 64 KiB of text, half in a task's name and half in another's actors | Drawn | 12 ms |
| 38 periods across of 25 events each, 948 by 79 | Drawn | 2.2 ms |
| 500 periods of one event, too wide across | Drawn down | 1.4 ms |
| 1000 commits on 50 branches, tagged commits merged into `main` in turn, too wide across | Drawn down | 2.9 ms |
| 1000 tasks one after the other, weekends excluded, in 20 sections, at 200 columns | Drawn | 1.6 ms |
| A task over 7500 years, 2.7 million days, one of them excluded | Drawn | About 1 ms |
| The same with a day excluded every year | Drawn | About 3 ms |
| 64 KiB of one mark lexers look ahead from, `&`, `<`, `~`, `:`, `.` or blank lines among them (`hostile_mark`) | Drawn or refused, as fast as 64 KiB of `x` | 20 ms at most |

### In WebAssembly

`wasm/`'s `render` under Node 24, JSON included, on the same machine, the fastest of five runs:

| Kind | Median | p95 | p99 | Slowest |
|---|--:|--:|--:|--:|
| Flowchart | 0.04 ms | 0.88 ms | 2.0 ms | 23 ms |
| Sequence | 0.06 ms | 0.57 ms | 0.73 ms | 1.5 ms |
| State | 0.07 ms | 0.38 ms | 0.47 ms | 3.9 ms |
| Class | 0.03 ms | 0.35 ms | 2.6 ms | 9.9 ms |
| ER | 0.05 ms | 0.31 ms | 1.7 ms | 1.8 ms |

A call gets 800000 steps (`max_steps`): the corpus's costliest drawing, `elk-legacy-preset-regression` at 100 columns, takes about 0.15 s; `fuzzed-subgraphs.mmd` is refused after about 0.1 s at 1000 columns and 0.25 s at 80.

### Found by fuzzing

- A 27 KiB flowchart took mermaid-rs-renderer 35 s to lay out.
  Mended where the mutation broke mermaid's grammar, 19 subgraphs and 149 edges, it is drawn in 0.5 s at 1000 columns.
  At 80 columns it spends the whole budget and is refused as `TooComplex` after 0.5 s (`benches/inputs/fuzzed-subgraphs.mmd`).
- A 2 KiB ER diagram, subgraphs named alike around a relationship repeated between two entities, is refused as `Unroutable` once the same edge is stuck in two placements: after 0.07 s at 200 columns, 0.19 s at most (`benches/inputs/fuzzed-er.mmd`).

## Tests, corpus and tools

### Fuzzing

`fuzz/` is seeded from `corpus/flowchart`, and from `corpus/sequence`, `corpus/class`, `corpus/state`, `corpus/er`, `corpus/block`, `corpus/architecture`, `corpus/requirement`, `corpus/mindmap`, `corpus/journey`, `corpus/timeline`, `corpus/git` and `corpus/gantt` for those kinds.

| Target | Feeds | Checks |
|---|---|---|
| `render` | Any source to `render` | It never panics and every row fits |
| `parse` | The flowchart parser alone, through `read_flowchart` | It never panics and keeps the limits |
| `parse_sequence`, `parse_class`, `parse_state`, `parse_er`, `parse_block`, `parse_architecture`, `parse_requirement`, `parse_mindmap`, `parse_journey`, `parse_timeline`, `parse_git`, `parse_gantt` | Those parsers, through `read_sequence`, `read_class`, `read_state`, `read_er`, `read_block`, `read_architecture`, `read_requirement`, `read_mindmap`, `read_journey`, `read_timeline`, `read_git` and `read_gantt` | The same |

Run one with `cargo +nightly fuzz run <target>`.
On stable, build a target with `cargo build --release --target <host>` and the sanitizer-coverage `RUSTFLAGS` cargo-fuzz passes, then run the binary.

Runs so far:


| Target | Time | Inputs | Found |
|---|---|--:|---|
| Flowchart parser | 10 min | 1.8 million | No panic, no input that took a second |
| Sequence parser | 10 min | 9.2 million | None |
| `render`, seeded with sequence diagrams | 20 min | 4.9 million | None |
| State parser | 10 min | 11.4 million | None |
| `render`, seeded with state diagrams | 20 min | 0.55 million | None |
| Class parser | 10 min | 14.8 million | None |
| ER parser | two runs | 7.5 million | None |
| `render`, seeded with class diagrams | 20 min | 0.24 million | None |
| `render`, seeded with ER diagrams | 10 min | 0.29 million | Subgraphs named alike holding each other overflowed a frame, mended; `fuzzed-er.mmd`, above |
| Block parser | 10 min | 9.8 million | None |
| `render`, seeded with block diagrams | 10 min | 0.61 million | None |
| Architecture parser | 10 min | 19.6 million | None |
| `render`, seeded with architecture diagrams | 10 min | 3.2 million | None |
| Requirement parser | 5 min | 1.7 million | None |
| `render`, seeded with requirement diagrams | 5 min | 0.38 million | None |
| Mindmap parser | 5 min | 2.5 million | None |
| `render`, seeded with mindmaps | 5 min | 1.1 million | None |
| Journey parser | 5 min | 5.8 million | None |
| `render`, seeded with user journeys | 5 min | 2.8 million | None |
| Timeline parser | 10 min | 11.2 million | None |
| Git graph parser | 5 min | 8.6 million | None |
| Gantt parser | 5 min | 3.4 million | A name read in a date, holding a sign below `0`, overflowed in `date_format` within seconds: mended before the run |
| Gantt parser, once it reads dates as `new Date` does | 5 min | 0.39 million | None |
| Gantt parser, seeded with long `excludes`, 5 s an input | 5 min | 0.06 million | None |
| `render`, seeded with gantt charts | 5 min | 0.06 million | None; a chart walking 3 million days for its `excludes` took 0.7 s in a release build, mended since |
| Flowchart, state, class and ER parsers, once at mermaid 12.4.1 | 4 min each | 3.1 million | None |
| `render`, seeded with flowcharts, state and ER diagrams, once at mermaid 12.4.1 | 4 min each | 0.27 million | None |

Read by mermaid itself, the 2785 state diagrams the state parser's fuzzing kept are accepted and refused alike, except where mermaid's YAML reader refuses a front matter, or over the node limit; the 1130 both read hold as many nodes and edges.

### Where things are

- [`corpus/`](corpus/README.md): Mermaid inputs harvested from the mermaid repo at a pinned release, one file per case, grouped by diagram kind.
- [`oracle/`](oracle/README.md): a Node script that records what the pinned `mermaid` accepts (level A) and the db of every kind drawn (level B), committed as JSON.
- Snapshot lists, each an insta snapshot per diagram:
  - `tests/spike/flowcharts.txt`: the 22 flowcharts of the spike, 19 from the corpus, `tests/spike/cached.mmd`, `tests/spike/decisions.mmd` and `tests/spike/collect-turn.mmd`; each passes the level C checks of `measure` (every node and label drawn whole, every edge joining both ends, nothing overlapping).
  - `tests/sequence/diagrams.txt`: sequence diagrams from the corpus and `tests/sequence/checkout.mmd`, at 100 columns; every corpus diagram mermaid accepts is drawn within 80 columns but two, with eight and ten participants side by side.
  - `tests/state/diagrams.txt`: state diagrams from the corpus and `tests/state/`, at 100 columns; every corpus diagram mermaid accepts is drawn within 80 columns and passes the level C checks, but for labels the layout leaves without room.
  - `tests/class/diagrams.txt`: class diagrams from the corpus and `tests/class/library.mmd`, at 100 columns, keeping the level C invariants; every corpus diagram mermaid accepts is drawn within 80 columns, keeping them too.
  - `tests/er/diagrams.txt`: ER diagrams from the corpus and `tests/er/shop.mmd`, at 100 columns, keeping the level C invariants; every corpus diagram mermaid accepts is drawn within 80 columns, those breaking the invariants only with wide characters the measures miscount or a comment cut past 60 columns.
  - `tests/block/diagrams.txt`: block diagrams from the corpus and `tests/block/services.mmd`, at 100 columns, keeping the level C invariants; every corpus diagram mermaid accepts is drawn within 80 columns and keeps them too.
  - `tests/architecture/diagrams.txt`: architecture diagrams from the corpus and `tests/architecture/platform.mmd`, at 100 columns, keeping the level C invariants; every corpus diagram mermaid accepts is drawn within 80 columns and keeps them too, the four widest only once folded or packed.
  - `tests/requirement/diagrams.txt`: requirement diagrams from the corpus and `tests/requirement/brakes.mmd`, at 100 columns; every corpus diagram is drawn within 80 columns and keeps the level C invariants.
  - `tests/mindmap/diagrams.txt`: mindmaps from the corpus and `tests/mindmap/launch.mmd`, at 30 and 80 columns; every corpus mindmap mermaid accepts is drawn within 30 to 120 columns and reads back as the same tree.
  - `tests/journey/diagrams.txt`: user journeys from the corpus and `tests/journey/first-renewal.mmd`, at 40 and 80 columns; every corpus journey is drawn within 30 to 120 columns and reads back with every task, score and actor.
  - `tests/timeline/diagrams.txt`: timelines from the corpus and `tests/timeline/releases.mmd`, at 40, 80 and 120 columns; every corpus timeline is drawn within 40 and within 80 columns.
  - `tests/git/diagrams.txt`: git graphs from the corpus and `tests/git/release.mmd`, at 40, 80 and 120 columns; every corpus git graph mermaid accepts is drawn within 40 and within 80 columns.
  - `tests/gantt/diagrams.txt`: gantt charts from the corpus and `tests/gantt/plan.mmd`, at 30, 80 and 120 columns; every corpus gantt chart mermaid draws is drawn within 20 to 120 columns, with no glyph from Symbols for Legacy Computing.
- [`scoreboard/`](scoreboard/README.md): every corpus flowchart, sequence, state, class, ER, block, architecture and requirement diagram, mindmap, user journey, timeline, git graph and gantt chart drawn by vt-mermaid and five other text renderers, mermaid 13 among them, measured the same way, results committed; a dev-only example, run by hand.
  It also writes [`docs/comparison.md`](docs/comparison.md).
- `benches/`: `limits` times a typical diagram of each kind and inputs built at each limit with divan; `corpus` times every corpus diagram of the kinds drawn and prints the spread of each.
  Both run with `cargo bench` only.
- [`wasm/`](wasm/src/lib.rs): the library built for WebAssembly, for the Claude Code plugin; a workspace member left out of the package, see [WebAssembly](#webassembly).
- [`claude-plugin/`](claude-plugin/README.md): the Claude Code mod drawing the `mermaid` blocks of Claude's replies, listed by the `vmeyet/claude-plugins` marketplace and by `.claude-plugin/marketplace.json`; see [The Claude Code mod](#the-claude-code-mod).
- `fuzz/`: a cargo-fuzz crate, its own workspace, out of the library's build; `scripts/check` only checks its `Cargo.lock` is current; see [Fuzzing](#fuzzing).
- `examples/agreement.rs`: compares mermaid-rs-renderer's parser with the oracle per kind; a dev-only program, so the library's API never sees the dependency.
- `examples/compare.rs`: prints each spike flowchart drawn by mermaid-text, then by vt-mermaid; mermaid-text is a dev-dependency only.

### WebAssembly

`wasm/` wraps `render` for the Claude Code plugin, which runs it in a JavaScript engine without WASI or a DOM.
- Its one export, `render(source, width)`, returns JSON: the rows of runs with their role and, where set, `colour` and `fill` as `#rrggbb`, `bold`, `italic`, `strikethrough`, `underline` and `url`, the index of the run's URL in the drawing's `urls`, or the kind of error and its message; its module doc gives the shape.
  Each URL is written once in `urls`, so 200 nodes linked to a 2 KiB URL make no more than the drawing's own JSON and one URL.
- It maps roles to names (`code` for `Role::Code`, `done`, `active` and `critical` for a gantt chart's bars) and errors to kinds, the plugin maps names to colours.
  A limit is any error `Error::is_limit` says is one, which the library decides with an exhaustive match, so a new limit never lands in `other`.
- wasm-bindgen writes the export and its glue, so the crate holds no `unsafe`; the plugin hands the compiled module to the glue's `initSync`.
- No deadline import: the library has no point to check one, so the limits alone bound a call, which the host cannot interrupt.
- `scripts/wasm` builds it with the `wasm` profile, link-time optimised, into `claude-plugin/vt.wasm` with `vt.js` and `vt.d.ts`; it needs the `wasm-bindgen` CLI at the version `Cargo.lock` pins.
- The build is the same bytes on any machine: `scripts/wasm` pins its own Rust toolchain and maps the Cargo home out of the paths it embeds.
- The three files are committed, as a marketplace install builds nothing; `wasm.yml` and `scripts/check` check a change to them, or to `src/`, `wasm/`, `Cargo.toml` or `Cargo.lock`, against a fresh build.
- `scripts/check` and CI lint it for `wasm32-unknown-unknown`, so a change breaking that target fails there.

### The Claude Code mod

`claude-plugin/` is a Claude Code mod: one `ui.render` hook on the terminal's `CodeBlock`, matched on the `mermaid` language.
- At the opening line it answers a dim placeholder, which holds the source back while the block streams.
- Closed, it draws the rows `render` returns as `Text` runs, each role a theme key so light and dark themes both work, a bold run at `weight="bold"` and an italic, struck through or underlined one with the `Text` prop of that name, and control characters stripped.
  A gantt chart's bars are `subtle` done, `permission` under way and `error` critical.
  A run's `colour` replaces its role's and its `fill` is its `backgroundColor`; the host brings `#rrggbb` down to what the terminal shows.
  A run with a `fill` and no `colour` is in black or white, whichever stands out more on the fill by WCAG's contrast, as a fill is the same in light and dark themes and the theme's text colour may not show on it.
  A `colour` without a `fill` stands on the terminal's background as written: the hook cannot read whether the theme is light or dark.
  A `code` run is in the label's colour on `userMessageBackground`, the theme's slight shift of the terminal's background behind the person's messages, unless its `fill` is set.
  With its `links` option on, a run with a `url` is inside a `Link` to it, which the host writes as an OSC 8 hyperlink.
  The option is off unless the person turns it on: on a terminal without OSC 8 the host writes the URL after each linked run, which breaks the drawing's columns, and neither `Link` nor the host's API offers a way to turn that off or to tell such a terminal apart.
- The width is the screen's, `e.viewport.columns`, less the two columns of the reply's `⏺`; a new width asks again.
  A screen with no column left answers `next(e)`: the width crosses to WebAssembly as a `u32`, where a negative one wraps round to the widest.
- Any refusal, a throw or a missing module answers `next(e)`, the engine's plain code block.
- The module is compiled once per load and handed to the glue's `initSync`; a call cannot be interrupted, and the limits bound it.
- Its tests run under `claude plugin test claude-plugin`, by hand: CI has no `claude` CLI.

### The published package

The package holds `src/`, the README, the licence, this page, and only the inputs and snapshots the library's own tests read, with `corpus/LICENSE-mermaid` for the mermaid inputs among them.
`scripts/check` packs it and runs its tests, except those reading the corpus, the oracle or a list of diagrams, whose names say `corpus`, `listed` or `spike`.
It unpacks the package outside the repository first and builds it in a target dir of its own, so no test binary of an earlier copy is reused.

## Dependencies

```text
vt-canvas ← vt-mermaid
```

- vt-mermaid depends on vt-canvas alone, from crates.io.
- vt-graph, the chart crate planned for chart kinds, is not published yet and depends on vt-canvas too.
- The parser and the layout are its own.
- `mermaid-rs-renderer` is a dev-dependency of `examples/agreement.rs` only.
- `wasm/` alone depends on wasm-bindgen, for its export, and serde_json, for its JSON.
