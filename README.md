# vt-mermaid

Mermaid diagrams drawn as text for the terminal: a pure Rust library that turns flowchart, sequence, state, class, ER, block and architecture source into a grid of styled cells.

```text
                                     ┌────────┐
                              ┌─yes─▸│ Deploy │
┌──────┐      ╱─────────────╲ │      └────────┘
│ Push ├─────▸│ Tests pass? ├─┤
└──────┘      ╲─────────────╱ │      ┌─────┐
      ▴                       └─no──▸│ Fix │
      │                              └┬────┘
      └───────────────────────────────┘
```

That is vt-mermaid's drawing of this source, checked by the [example](#example) below:

```mermaid
flowchart LR
  A[Push] --> B{Tests pass?}
  B -->|yes| C[Deploy]
  B -->|no| D[Fix]
  D --> A
```

## Why use it

- **It reads Mermaid as mermaid does.**
  The parsers are mermaid 12.3.0's own, rewritten by hand.
  On mermaid's own test corpus, they accept and refuse every input as mermaid does, and read the same nodes, edges and labels.
- **It fits the width you give.**
  A drawing too wide is laid out again, tighter, until it fits, or you get `Error::TooWide` and can fall back.
- **It is safe on untrusted input.**
  No I/O, no clock, no environment; every size has a limit, and a limit hit is a typed error, never a panic.
- **You choose the colours.**
  Each cell carries a `Paint`: its `Role` (node, edge, label, group, code), and the RGB colours the source's styles set, never an ANSI escape.
- **It is fast.**
  The median diagram of mermaid's corpus is drawn in tens of microseconds.

How it compares with other text renderers of Mermaid, at 80 columns.
The numbers are mean scores out of 100 from [`docs/comparison.md`](https://github.com/vmeyet/vt-mermaid/blob/main/docs/comparison.md), which also gives the rules of this score, our own, and the weak spots.

| Tool | Flowchart | Sequence | State | Class | ER | Block | Architecture |
|---|--:|--:|--:|--:|--:|--:|--:|
| vt-mermaid 0.2.0 | 95.7 | 99.0 | 99.1 | 98.6 | 99.2 | 99.6 | 97.0 |
| mermaid-text 0.58.0 | 80.9 | 40.8 | 62.3 | 21.2 | 47.7 | 93.2 | 52.5 |
| mermaid-ascii 1.6.2 | 75.1 | 52.3 | 0.0 | 0.0 | 80.5 | 0.0 | 0.0 |
| beautiful-mermaid 1.1.3 | 60.7 | 65.3 | 79.7 | 74.9 | 73.1 | 0.0 | 0.0 |
| termaid 0.14.1 | 94.7 | 85.7 | 83.1 | 83.9 | 85.5 | 97.0 | 82.8 |

mermaid-ascii draws no state, class, block or architecture diagram, and beautiful-mermaid no block or architecture diagram, so they score 0 there.

## Install

```sh
cargo add vt-mermaid
```

The minimum supported Rust version is 1.92.

## Example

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
        "                              ┌─yes─▸│ Deploy │",
        "┌──────┐      ╱─────────────╲ │      └────────┘",
        "│ Push ├─────▸│ Tests pass? ├─┤",
        "└──────┘      ╲─────────────╱ │      ┌─────┐",
        "      ▴                       └─no──▸│ Fix │",
        "      │                              └┬────┘",
        "      └───────────────────────────────┘",
    ]
);
# Ok::<(), vt_mermaid::Error>(())
```

- `GlyphSet::Ascii` draws the same in ASCII characters only.
- `Canvas::rows` gives each row as runs of text sharing a `Paint`, for you to colour, and an `Emphasis`: `run.emphasis.is_bold()`, `is_italic()`, `is_strikethrough()` and `is_underline()` say where a label's markup asks for bold, italic, struck through or underlined text.
- `run.role.role` is the `Role` to map to your palette; `run.role.colour` and `run.role.fill`, where set, are the colours a `classDef`, `style` or `linkStyle` gives the cells and the space behind them.

## In Claude Code

The [Claude Code mod](https://github.com/vmeyet/vt-mermaid/blob/main/claude-plugin/README.md) draws the ` ```mermaid ` blocks of Claude's replies, in your theme's colours:

![Claude replies with a mermaid block, drawn as a coloured diagram](https://raw.githubusercontent.com/vmeyet/vt-mermaid/main/claude-plugin/demo/demo.gif)

At the prompt of a Claude Code session in the terminal:

```text
/plugin marketplace add vmeyet/vt-mermaid
/plugin install vt-mermaid@vt-mermaid
```

## What it draws

| Header | Drawn as |
|---|---|
| `flowchart`, `graph` | Nodes in their shapes, subgraphs as frames, edges routed at right angles with their labels |
| `sequenceDiagram` | Participants side by side, messages, notes, activations and blocks from top to bottom |
| `stateDiagram`, `stateDiagram-v2` | States, start and end dots, choices, forks and joins, composite states as frames, concurrent regions, notes |
| `classDiagram` | Classes as boxes of compartments, relations with their UML heads and cardinalities, namespaces, notes |
| `erDiagram` | Entities as tables of attributes, relationships with crow's feet and roles, subgraphs |
| `block`, `block-beta` | Blocks in their shapes on the grid the source lays out, composites as frames, edges routed at right angles with their labels |
| `architecture-beta` | Services as boxes under their icon's name, junctions, groups as frames, edges through the sides they name, on a grid |

- Any other kind mermaid knows (`pie`, `gantt`, `xychart`…) is `Error::Unsupported`.
- A drawing too wide is laid out again, tighter, its labels wrapped narrower and its ranks folded, until it fits `max_width` or no form does.
  A flowchart, state, class or ER diagram flowing sideways may come out turned upright: `LR` drawn as `TB`, `RL` as `BT`.
  Draw it again wider to see it as written.
- A `graph` or `flowchart` with nothing after its header is an empty canvas, 0 by 0: mermaid accepts it and draws nothing.

## Links

A flowchart's `click A "https://…"` and `click A href "https://…"` link every cell of node `A`'s rectangle to the URL: each `Run` of it carries the URL in `url`, for you to write as an OSC 8 hyperlink.
A `click` running a callback is left out, as mermaid runs none at its default security level, `strict`.
A URL running a script (`javascript:`, `data:`, `vbscript:`), which mermaid blanks, links nothing.

## Settings

`render(source, max_width)` draws with the defaults; `render_with(source, settings)` takes `Settings`:

```rust
use vt_mermaid::{LongWords, Settings};

let settings = Settings::new(60).long_words(LongWords::Cut);
let canvas = vt_mermaid::render_with("flowchart TB\n  A[a-word-far-too-long-for-one-line-of-a-node]", settings)?;
# Ok::<(), vt_mermaid::Error>(())
```

| Setting | Means | Default |
|---|---|---|
| `max_width` | The most columns the drawing may take; over vt-canvas's 1000 (`MAX_WIDTH`) it counts as 1000 | Given to `Settings::new` |
| `long_words` | A word wider than a label's line is broken over lines (`LongWords::Break`) or cut with `⋯` (`LongWords::Cut`) | `Break` |
| `max_steps` | The most steps a graph's layout and routing may take before `TooComplex`; a host that cannot interrupt a call sets it lower | 6 million (`MAX_STEPS`), also the most |
| `styles` | The colours and lines the source's styles ask for are drawn (`Styles::Drawn`) or left out (`Styles::Ignored`), every cell then carrying its role alone | `Drawn` |

## Roles

| `Role` | Cells |
|---|---|
| `Node` | A node's border, a participant's box or figure |
| `Edge` | A line between nodes, a lifeline or a message, and its tips |
| `Label` | Text: a node's name, an edge's label, a message |
| `Group` | A frame around nodes, a sequence block, a note, and its title |
| `Code` | Text inside `<code>` in a label, as wide as written, to draw on a soft background |
| `Plain` | Empty cells |

## Styles

A flowchart's `classDef`, `class`, `:::`, `style` and `linkStyle`, and a state diagram's `classDef`, `class`, `:::` and `style`, are drawn as mermaid applies them: `style` over the classes, a flowchart's classes over `classDef default`, an edge's `linkStyle` over `linkStyle default`.

| Declaration | Drawn |
|---|---|
| `stroke` | The colour of a node's border, of an edge's line and tips |
| `color` | The colour of a node's or an edge's text |
| `fill` | The colour behind a node's text, inside its border |
| `stroke-width` | Heavy lines (`┏━┓`) from 3px |
| `stroke-dasharray` | Dashed lines (`╌ ╎`) |

A sequence diagram draws a `box`'s frame in its colour, and a `rect`'s frame and the messages inside it in the `rect`'s colour.

Colours are read as `#rgb`, `#rrggbb`, `#rgba`, `#rrggbbaa`, `rgb(…)`, `rgba(…)`, `hsl(…)`, `hsla(…)` and CSS's names.
A terminal cell cannot blend a colour, so its alpha only says whether it is drawn: a line or text colour under 0.1 is none, and a fill under 0.5 is none, as a faint fill would draw a solid block.
A value that is no colour, or a `stroke-width` or `stroke-dasharray` that cannot be read, is dropped, as CSS drops it, and the earlier value stays; `none` clears it.

## Errors and limits

Mermaid source is untrusted input: every size is bounded before work starts, and a limit hit is an `Error` you can match, never a panic.

| Error | When |
|---|---|
| `TooLong` | The source is over 64 KiB (`MAX_SOURCE_BYTES`) |
| `Invalid` | Mermaid would refuse the source; `reason` says why |
| `Unsupported` | A kind mermaid knows but not drawn here; `kind` is the source's first word |
| `TooManyNodes`, `TooManyEdges` | A graph over 200 nodes (`MAX_NODES`) or 150 edges (`MAX_EDGES`); the count is where reading stopped |
| `TooManyColumns` | A block diagram's grid over 250 columns (`MAX_COLUMNS`), or a block spanning more |
| `TooManyParticipants`, `TooManyMessages` | A sequence diagram over 50 participants (`MAX_PARTICIPANTS`) or 1000 messages (`MAX_MESSAGES`) |
| `TooManyClasses`, `TooManyStyledIds`, `TooManyDeclarations`, `TooManyNodeClasses` | Styles over 200 classes (`MAX_CLASSES`), 200 ids in one statement (`MAX_STYLED_IDS`), 100 declarations in one style (`MAX_DECLARATIONS`) or 50 classes on one node (`MAX_NODE_CLASSES`) |
| `UrlTooLong` | A `click` URL over 2048 bytes as written, entities such as `#35;` counted as typed (`MAX_URL_BYTES`) |
| `TooLarge` | The routing grid over 250000 cells (`MAX_AREA`) or the canvas over a million (`MAX_CELLS`); `max_cells` says which |
| `TooWide` | No form of the drawing fits `max_width`; `width` is the narrowest found, for a caller that falls back |
| `Unroutable` | An edge finds no path whatever the placement |
| `TooComplex` | Laying out and routing the edges took more steps than `max_steps`, 6 million at most (`MAX_STEPS`): a bound on the work, the same on every machine |

Mermaid's own corpus is drawn in tens of microseconds at the median and about 50 ms at the slowest.
An input spending the whole budget is refused after about 0.5 s on an Apple M5; 800000 steps take 50 to 160 ms.

## Safety

**Sanitize before printing.**
`Invalid::reason`, `Unroutable::from` and `Unroutable::to` quote the source, and so do the labels on the canvas.
Pass them through your terminal sanitizer, as you would any untrusted text.
`Unsupported::kind` holds at most 32 ASCII letters, digits and `-`.
A `Run::url` holds no control character, so it cannot end the escape it is written in, nor a mark turning text right to left, but it is still the source's: a terminal opens it as the person clicks.
A `file:` URL or one of a custom scheme (`vscode:`) is kept, as mermaid keeps it: check the scheme before opening it if that matters to you.

vt-mermaid itself never prints, reads files or the environment, or looks at the clock.

## Not part of the API

- The `measure` feature adds `measure`, the exact geometry of a drawing for the [scoreboard](https://github.com/vmeyet/vt-mermaid/blob/main/scoreboard/README.md); it is unstable and may change in any release.
- The parsers alone, for fuzzing, are built only with `--cfg fuzzing`.

## Learn more

| Page | What it says |
|---|---|
| [`docs/comparison.md`](https://github.com/vmeyet/vt-mermaid/blob/main/docs/comparison.md) | vt-mermaid and four other text renderers on every diagram of mermaid's corpus: scores, speed, drawings side by side, weak spots |
| [`ARCHITECTURE.md`](https://github.com/vmeyet/vt-mermaid/blob/main/ARCHITECTURE.md) | How the crate is built: its contract, limits and timings, and how each kind is read and laid out |
| [`scoreboard/`](https://github.com/vmeyet/vt-mermaid/blob/main/scoreboard/README.md) | How the comparison is measured |
| [`AGENTS.md`](https://github.com/vmeyet/vt-mermaid/blob/main/AGENTS.md) | How to work on the code |

vt-mermaid draws on [vt-canvas](https://crates.io/crates/vt-canvas), a grid of styled cells with lines, boxes and junctions.

## License

MIT.
The test inputs taken from mermaid are © Knut Sveidqvist and the mermaid contributors, under the MIT license in [`corpus/LICENSE-mermaid`](https://github.com/vmeyet/vt-mermaid/blob/main/corpus/LICENSE-mermaid).
