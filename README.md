# vt-mermaid

Draw [Mermaid](https://mermaid.js.org) diagrams as text in the terminal.
vt-mermaid is a Rust library: give it Mermaid source and a width, get back a drawing made of characters.

![Claude Code replies with two mermaid blocks, drawn as coloured diagrams](https://raw.githubusercontent.com/vmeyet/vt-mermaid/main/claude-plugin/demo/demo.gif)

*vt-mermaid inside [Claude Code](#in-claude-code): Claude writes Mermaid, you see a diagram.*

## From Mermaid to text

This Mermaid source:

```mermaid
flowchart LR
  A[Push] --> B{Tests pass?}
  B -->|yes| C[Deploy]
  B -->|no| D[Fix]
  D --> A
```

is drawn like this:

```text
                                     ┌────────┐
                              ┌─yes─►│ Deploy │
┌──────┐      ╱─────────────╲ │      └────────┘
│ Push ├─────►│ Tests pass? ├─┤
└──────┘      ╲─────────────╱ │      ┌─────┐
      ▲                       └─no──►│ Fix │
      │                              └┬────┘
      └───────────────────────────────┘
```

## Install

```sh
cargo add vt-mermaid
```

You need Rust 1.92 or newer.

## Use it

```rust
use vt_mermaid::GlyphSet;

let source = "flowchart LR
  A[Push] --> B{Tests pass?}
  B -->|yes| C[Deploy]
  B -->|no| D[Fix]
  D --> A";
let canvas = vt_mermaid::render(source, 80)?;

let lines: Vec<String> = canvas.lines(GlyphSet::Unicode).map(|line| line.trim_end().to_owned()).collect();
assert_eq!(
    lines,
    [
        "                                     ┌────────┐",
        "                              ┌─yes─►│ Deploy │",
        "┌──────┐      ╱─────────────╲ │      └────────┘",
        "│ Push ├─────►│ Tests pass? ├─┤",
        "└──────┘      ╲─────────────╱ │      ┌─────┐",
        "      ▲                       └─no──►│ Fix │",
        "      │                              └┬────┘",
        "      └───────────────────────────────┘",
    ]
);
# Ok::<(), vt_mermaid::Error>(())
```

- `render(source, 80)` draws the diagram at most 80 columns wide.
- `canvas.lines(GlyphSet::Unicode)` gives plain text lines.
  `GlyphSet::Ascii` draws with ASCII characters only.
  Use it in a terminal that draws ambiguous-width characters, such as `▲ ▼` and the box lines, two columns wide.
- `canvas.rows(GlyphSet::Unicode)` gives each line as runs of text, with what you need to colour them (see [Colours](#colours)).

## What it draws

```text
Flowchart                                    State

┌───────┐      ╭────────╮      ╭──────╮             ┌───────┐            ┌────────┐
│ Write ├─────►│ Review ├─────►( Ship )      ●─────►│ Draft ├──approve──►│ Merged ├─────►◉
└───────┘      ╰────────╯      ╰──────╯             └───────┘            └────────┘

Sequence                  Class

┌─────┐      ┌─────┐      ┌───────────────┐
│ App │      │ API │      │    Animal     │
└──┬──┘      └──┬──┘      ├───────────────┤      ┌─────┐
   │            │         │ +name: String │◅─────┤ Dog │
   │ GET /order │         ├───────────────┤      └─────┘
   │───────────►│         │ +speak()      │
   │            │         └───────────────┘
   │   200 OK   │
   │◄╌╌╌╌╌╌╌╌╌╌╌│
   │            │
┌──┴──┐      ┌──┴──┐
│ App │      │ API │
└─────┘      └─────┘

ER                                      Block

┌──────────┐             ┌───────┐      ┌─────┐    ┌─────┐    ┌────┐
│ CUSTOMER │┼┼─places──o<│ ORDER │      │ Web │    │ API │    │ DB │
└──────────┘             └───────┘      └─────┘    └─────┘    └────┘

Architecture                            Timeline

┌────────────┐        ┌────────────┐    ╭──────╮  ╭──────╮
│ [internet] ├───────►│ [database] │    │ 2024 │  │ 2025 │
│    Web     │        │     DB     │    ╰───┬──╯  ╰───┬──╯
└────────────┘        └────────────┘    ────┼─────────┼──►
                                            ╎         ╎
                                         Draft     Review

                                                    Ship

Git graph                               Gantt

                    [v1]                Build                 ┊
main  ●─────┬───────●─────┬◉              Parse   ████████    ┊
      init  │       fix   │               Draw            ██████████
            │             │             Ship                  ┊
dev         └●────────────┘               Release             ┊     ██████
             feat                                 ────────────┴───────────
                                                            Mar 10

Requirement

┌────────────────┐                  ┌─────────────────┐
│  <<Element>>   │                  │ <<Requirement>> │
│     brake      ├╌╌<<satisfies>>╌╌►│    safe_stop    │
├────────────────┤                  ├─────────────────┤
│ Type: firmware │                  │ Risk: High      │
└────────────────┘                  └─────────────────┘

Mindmap

Trip
├── Before
│   ├── 📖 Read about the city
│   └── Book the train
└── There
    ├── Walk
    └── Eat

Journey

Go to work     Score  Actors
  Make tea     ●●●●●  Me
  Go upstairs  ●●●○○  Me
  Do work      ●○○○○  Me, Cat
```

| Mermaid header | What you get |
|---|---|
| `flowchart`, `graph` | Nodes in their shapes, subgraphs as frames, edges with their labels |
| `sequenceDiagram` | Participants, messages, notes, activations and blocks (`loop`, `alt`…) |
| `stateDiagram`, `stateDiagram-v2` | States, start and end dots, choices, forks and joins, composite states, notes |
| `classDiagram` | Classes with their members, relations with UML arrow heads, namespaces, notes |
| `erDiagram` | Entities with their attributes, relationships with crow's feet |
| `block`, `block-beta` | Blocks on the grid the source sets, composite blocks as frames |
| `architecture-beta` | Services, junctions and groups, edges on the sides the source names |
| `requirementDiagram` | Requirements and elements with their fields, relations named by their type, a crossed ring (`⊕`) at what contains |
| `mindmap` | An outline: each topic under its parent, siblings in order, icons as symbols; a long text wraps |
| `journey` | A row per task under its section: its score on a scale, `●●●○○`, with its number when it is not a whole one or a half (`●●●◐○`) from 0 to 5, then its actors; under its name when too narrow |
| `timeline` | Periods side by side over their events, under their sections; one under the other when too wide or with `TD` |
| `gitGraph` | A lane per branch, commits with their ids and tags, merges and cherry-picks; one commit per row when its texts do not fit across whole, or with `TB` or `BT` |
| `gantt` | Tasks as bars on a time axis, done, active and critical told apart, milestones, sections, `vert` markers and a dotted line up from each date; long names wrapped, and over their bars when too narrow |

An edge the source repeats is one line with its count, `──×4──►`, `--x4-->` in ASCII, after its label when it has one, `──read ×4──►`.
A front matter's `title` stands over the drawing, on the kinds mermaid draws it on.

Other kinds (`pie`, `xychart`, `sankey`…) return `Error::Unsupported`.

## Features

- **Reads Mermaid like Mermaid does.**
  The parsers follow mermaid 12.4.1.
  On mermaid's own test diagrams, they accept and refuse the same sources and find the same nodes, edges and labels.
- **Fits your width.**
  A drawing too wide is laid out again, tighter, until it fits.
  A sideways diagram (`LR`) may come out upright (`TB`) to fit.
  If nothing fits, you get `Error::TooWide` with the width it needs.
- **You choose the colours.**
  Each cell says what it is part of: a node, an edge, a label, a group, code, a gantt bar done, active or critical, or a numbered branch of a git graph or mindmap.
  You map these [roles](#colours) to your own palette.
  No ANSI codes come out of the library.
- **Text styles.**
  Labels can use `<b>`, `<i>`, `<s>`, `<u>`, `**bold**` and `*italic*`.
  They come out bold, italic, struck through or underlined, where mermaid shows them so.
  Text in `<code>` gets its own role, so you can draw it on a soft background.
- **Icons.**
  Font Awesome icons in labels (`fa:fa-check`, `fa:fa-user`…) are drawn as symbols (`✓`, `☻`).
- **Links.**
  `click A "https://…"` links node `A` to the URL, for you to write as a terminal hyperlink (OSC 8).
- **Mermaid styles.**
  `classDef`, `class`, `:::`, `style` and `linkStyle` set colours, heavy lines (`┏━┓`) and dashed lines (`╌ ╎`).
- **Safe on untrusted input.**
  It never reads files, the clock or the environment.
  Every size has a limit, and a limit hit is an error you can match, never a panic.
- **Fast.**
  A typical diagram is drawn in tens of microseconds.

## How it compares

Mean score out of 100 at 80 columns, on every diagram of each kind in mermaid's test corpus.
The score is our own: [`docs/comparison.md`](https://github.com/vmeyet/vt-mermaid/blob/main/docs/comparison.md) gives its rules, the drawings side by side, and our known weak spots.

| Tool | Flowchart | Sequence | State | Class | ER | Block | Architecture | Requirement | Mindmap | Journey | Timeline | Git graph | Gantt |
|---|--:|--:|--:|--:|--:|--:|--:|--:|--:|--:|--:|--:|--:|
| vt-mermaid 0.6.1 | 95.7 | 99.0 | 99.2 | 98.5 | 99.6 | 99.6 | 97.0 | 99.6 | 100.0 | 100.0 | 100.0 | 99.1 | 100.0 |
| mermaid-text 0.58.0 | 77.6 | 40.9 | 61.6 | 21.1 | 46.8 | 93.2 | 52.5 | 68.3 | 89.5 | 52.4 | 82.9 | 56.4 | 35.2 |
| mermaid-ascii 1.6.2 | 75.1 | 52.7 | 0.0 | 0.0 | 79.6 | 0.0 | 0.0 | 0.0 | 0.0 | 0.0 | 0.0 | 0.0 | 0.0 |
| beautiful-mermaid 1.1.3 | 65.0 | 65.3 | 79.4 | 75.2 | 73.4 | 0.0 | 0.0 | 0.0 | 0.0 | 0.0 | 0.0 | 0.0 | 0.0 |
| termaid 0.14.1 | 94.5 | 86.0 | 83.6 | 84.2 | 86.0 | 97.0 | 82.8 | 0.0 | 87.5 | 86.0 | 98.0 | 87.1 | 83.9 |
| mermaid 13.0.0 | 94.4 | 93.5 | 98.0 | 96.1 | 98.3 | 97.2 | 94.9 | 96.0 | 99.4 | 97.1 | 99.3 | 95.2 | 100.0 |

A tool that does not draw a kind scores 0 there.

## In Claude Code

The [Claude Code mod](https://github.com/vmeyet/vt-mermaid/blob/main/claude-plugin/README.md) draws the ` ```mermaid ` blocks of Claude's replies in your terminal, in your theme's colours.
At the prompt of a Claude Code session:

```text
/plugin marketplace add vmeyet/claude-plugins
/plugin install vt-mermaid@vmeyet
```

The older `/plugin marketplace add vmeyet/vt-mermaid` still works.

## Settings

`render(source, max_width)` uses the defaults.
`render_with(source, settings)` takes `Settings`:

```rust
use vt_mermaid::{LongWords, Settings};

let settings = Settings::new(60).long_words(LongWords::Cut);
let canvas = vt_mermaid::render_with("flowchart TB\n  A[a-word-far-too-long-for-one-line-of-a-node]", settings)?;
# Ok::<(), vt_mermaid::Error>(())
```

| Setting | What it does | Default |
|---|---|---|
| `max_width` | The most columns the drawing may take, up to 1000 (`MAX_WIDTH`) | Given to `Settings::new` |
| `long_words` | A word too long for its line is broken over lines (`LongWords::Break`) or cut with `⋯` (`LongWords::Cut`) | `Break` |
| `max_steps` | How much work the layout, or a gantt's walk over excluded days, may do before it gives up with `TooComplex`. Lower it to make slow diagrams fail sooner | 6 million (`MAX_STEPS`), also the most |
| `styles` | Draw the source's colours and line styles (`Styles::Drawn`) or ignore them (`Styles::Ignored`) | `Drawn` |

## Colours

`canvas.rows(…)` gives each line as a list of `Run`s.
A run is some text plus how to draw it:

| Field | Holds |
|---|---|
| `run.text` | The characters |
| `run.role.role` | The `Role` of the cells, to map to your palette |
| `run.role.colour`, `run.role.fill` | The text and background colours the source's styles set, if any |
| `run.emphasis` | `is_bold()`, `is_italic()`, `is_strikethrough()`, `is_underline()` |
| `run.url` | The URL of a linked node, if any |

| `Role` | Cells |
|---|---|
| `Node` | A node's border, a participant's box, a gantt chart's bar |
| `Edge` | A line between nodes, a message, a lifeline, and their arrow heads |
| `Label` | Text: a node's name, an edge's label, a message |
| `Group` | A frame around nodes, a sequence block, a note, and its title |
| `Code` | Text inside `<code>` in a label |
| `Done`, `Active`, `Critical` | A gantt chart's bar for a task done, under way or critical |
| `Grid` | A gantt chart's date lines, up from its axis behind the bars |
| `Series(n)` | A branch of a git graph (its line, commits and name) or of a mindmap (its lines and first name) |
| `Plain` | Empty cells |

`Series(n)` lets you give each branch a colour of its own, as mermaid does.
`n` counts from 0 in the order drawn, and starts over after 8 git branches or 11 mindmap branches, as in mermaid.
It is always under `Role::MAX_SERIES` (12); with fewer colours, take `n` modulo their count.
If you want no colours for branches, draw `Series` as you draw `Label`: it holds names as well as lines.
`Grid` only helps reading the axis, so give it a colour fainter than `Edge`, or the same one.
`Role` may get new variants, so end your `match` with a default text colour.

This prints a diagram with one ANSI colour per role:

```rust
use vt_mermaid::{GlyphSet, Role};

let canvas = vt_mermaid::render("flowchart LR\n  A[Push] --> B[Deploy]", 80)?;
for row in canvas.rows(GlyphSet::Unicode) {
    let line: String = row
        .into_iter()
        .map(|run| {
            let colour = match run.role.role {
                Role::Node => "35",
                Role::Edge | Role::Grid => "90",
                Role::Label => "97",
                Role::Group => "34",
                Role::Series(n) => ["36", "33", "32", "35", "34", "31"][usize::from(n) % 6],
                _ => "39",
            };
            format!("\x1b[{colour}m{}\x1b[0m", run.text)
        })
        .collect();
    println!("{line}");
}
# Ok::<(), vt_mermaid::Error>(())
```

## Errors and limits

Mermaid source is untrusted input.
Every size has a limit, checked before the work starts.
Going over a limit is an `Error` you can match, never a panic.
`Error::is_limit` tells limits apart from other errors.

| Error | When |
|---|---|
| `Invalid` | Mermaid would refuse the source. `reason` says why |
| `Unsupported` | A kind of diagram vt-mermaid does not draw yet. `kind` is the source's first word |
| `TooWide` | No layout fits `max_width`. `width` is the narrowest found, so you can try again wider or show the source |
| `Unroutable` | An edge finds no path |
| `TooComplex` | The layout, or a gantt's walk over excluded days, needed more than `max_steps` steps, the same on every machine |
| `TooLong` | The source is over 64 KiB |
| `TooManyNodes`, `TooManyEdges` | Over 200 nodes or 150 edges |
| `TooManyParticipants`, `TooManyMessages` | A sequence diagram over 50 participants or 1000 messages |
| `TooManyEvents` | A timeline over 1000 sections, periods and events together |
| `TooManyCommits`, `TooManyBranches` | A git graph over 1000 commits or 50 branches |
| `TooManyTasks` | A gantt chart or a user journey over 1000 tasks |
| `TooManyTopics` | A mindmap over 1000 topics |
| `TooManyColumns` | A block diagram over 250 columns |
| `TooManyClasses`, `TooManyStyledIds`, `TooManyDeclarations`, `TooManyNodeClasses` | Too many styles: over 200 classes, 200 ids in one statement, 100 declarations in one style, or 50 classes on one node |
| `UrlTooLong` | A `click` URL over 2048 bytes |
| `TooLarge` | The diagram is too big: over 250,000 cells while placing it, or over a million in the result |

The slowest diagram of mermaid's corpus takes about 50 ms.
A diagram that uses the whole `max_steps` budget is refused after about 0.5 s.
[`src/error.rs`](https://github.com/vmeyet/vt-mermaid/blob/main/src/error.rs) lists every limit and what it counts.

## Safety

- vt-mermaid never prints, reads files, reads the environment or looks at the clock.
- Labels on the canvas, `Invalid::reason`, `Unroutable::from` and `Unroutable::to` contain text from the source.
  Clean them for your terminal before you print them, as you would any untrusted text.
- `Run::url` holds no control character, so it cannot break out of the OSC 8 escape you write it in.
  It is still the source's URL: check its scheme before you open it if that matters to you.
  Script URLs (`javascript:`, `data:`, `vbscript:`) link nothing, and a `click` running a callback is ignored, as in mermaid.

## Learn more

| Page | What it says |
|---|---|
| [`docs/comparison.md`](https://github.com/vmeyet/vt-mermaid/blob/main/docs/comparison.md) | vt-mermaid and five other tools, mermaid 13 among them, on mermaid's corpus: scores, speed, drawings side by side, weak spots |
| [`ARCHITECTURE.md`](https://github.com/vmeyet/vt-mermaid/blob/main/ARCHITECTURE.md) | How it works inside, why, and where it differs from mermaid |
| [`claude-plugin/`](https://github.com/vmeyet/vt-mermaid/blob/main/claude-plugin/README.md) | The Claude Code mod |
| [`AGENTS.md`](https://github.com/vmeyet/vt-mermaid/blob/main/AGENTS.md) | How to work on the code |

vt-mermaid draws on [vt-canvas](https://crates.io/crates/vt-canvas), a grid of styled cells with lines, boxes and junctions.

## License

MIT.
The test inputs taken from mermaid are © Knut Sveidqvist and the mermaid contributors, under the MIT license in [`corpus/LICENSE-mermaid`](https://github.com/vmeyet/vt-mermaid/blob/main/corpus/LICENSE-mermaid).
