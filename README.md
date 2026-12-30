# vt-mermaid

A Rust library that draws [Mermaid](https://mermaid.js.org) diagrams as text, for the terminal.

![Claude Code replies with two mermaid blocks, drawn as coloured diagrams](https://raw.githubusercontent.com/vmeyet/vt-mermaid/main/claude-plugin/demo/demo.gif)

*vt-mermaid inside [Claude Code](#in-claude-code): Claude writes Mermaid, you see a diagram.*

You give it Mermaid source and a width:

```text
flowchart LR
  A[Push] --> B{Tests pass?}
  B -->|yes| C[Deploy]
  B -->|no| D[Fix]
  D --> A
```

You get back a drawing made of characters:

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

## Why use it

- **It draws 14 kinds of diagram**, from flowcharts to gantt charts: [see them all](#what-it-draws).
- **It reads Mermaid as Mermaid does.**
  On mermaid's own test diagrams, over 3,600 of them, it accepts and refuses the same sources as mermaid 12.4.1 and finds the same nodes, edges and labels.
- **It fits your width.**
  A drawing too wide is laid out again, tighter, and a sideways flowchart may be turned upright.
- **You choose the colours.**
  Each piece of text says what it is part of, and you map that to [your palette](#colours).
- **It is safe on untrusted input.**
  Every size has a limit, and going over one is an [error](#errors-and-limits), never a panic.
- **It is fast.**
  Half of those test diagrams are drawn in under 0.1 ms, and the slowest in under 50 ms ([measured](https://github.com/vmeyet/vt-mermaid/blob/main/docs/comparison.md#speed) on an Apple M5).

## Install

```sh
cargo add vt-mermaid
```

You need Rust 1.92 or newer.

## First use

```rust
use vt_mermaid::GlyphSet;

fn main() -> Result<(), vt_mermaid::Error> {
    let source = "flowchart LR
        A[Push] --> B[Test] --> C[Deploy]";
    let canvas = vt_mermaid::render(source, 80)?;
    for line in canvas.lines(GlyphSet::Unicode) {
        println!("{line}");
    }
    Ok(())
}
```

- `render(source, 80)` draws the diagram at most 80 columns wide.
- `canvas.lines(…)` gives plain lines of text, and `canvas.rows(…)` gives them with what you need to [colour them](#colours).
- `GlyphSet::Ascii` draws with ASCII characters only, for a terminal that shows `▲ ▼` or the box lines two columns wide.

## What it draws

Every drawing here is what `render` gives at 80 columns for a file of [`tests/readme/`](https://github.com/vmeyet/vt-mermaid/tree/main/tests/readme).

### Flowchart

Nodes in their shapes, subgraphs as frames, edges with their labels.
An arrow the source repeats is one line with its count, `×3` here.

```text
                      ╭─ Server ──────────────────╮
                      │                           │
                      │              ╭──────────╮ │
                      │      ┌──────►├──────────┤ │
╭─────╮               │ ┌────┴┐      │ Database │ │
( App )───request ×3──┼►│ API ├╌┐    ╰──────────╯ │
╰─────╯               │ └─────┘ ╎                 │
                      │         ╎    ┌──────┐     │
                      │         └╌╌╌►│ Logs │     │
                      │              └──────┘     │
                      │                           │
                      ╰───────────────────────────╯
```

### Sequence diagram

Messages, notes, activations and blocks such as `loop` and `alt`.

```text
┌─────┐          ┌─────┐
│ App │          │ API │
└──┬──┘          └──┬──┘
   │                │
   │ GET /orders/42 │
   │───────────────►│
   │                │
   │                │ ╭───────────────────────╮
   │                │ │ Reads the cache first │
   │                │ ╰───────────────────────╯
   │                │
 ┌─ alt [found] ──────┐
 │ │                │ │
 │ │     200 OK     │ │
 │ │◄╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌│ │
 │ │                │ │
 ├╌ [missing] ╌╌╌╌╌╌╌╌┤
 │ │                │ │
 │ │ 404 Not Found  │ │
 │ │◄╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌│ │
 │ │                │ │
 └────────────────────┘
   │                │
┌──┴──┐          ┌──┴──┐
│ App │          │ API │
└─────┘          └─────┘
```

### Class diagram

Classes with their members, UML arrow heads, namespaces and notes.

```text
           ┌─────────────────┐
           │   «interface»   │
           │      Shape      │
           ├─────────────────┤
           │ +area() : float │
           └─────────────────┘
                    △
         ┌╌╌╌╌╌╌╌╌╌╌┴╌╌╌╌╌╌╌╌╌╌╌┐
         ╎                      ╎
┌────────┴────────┐    ┌────────┴────────┐
│     Circle      │    │     Square      │
├─────────────────┤    ├─────────────────┤
│ -radius float   │    │ -side float     │
├─────────────────┤    ├─────────────────┤
│ +area() : float │    │ +area() : float │
└─────────────────┘    └─────────────────┘
```

### State diagram

States with their start and end, choices, forks, notes, and states inside states.

```text
       ┌───────┐
●─────►│ Draft ├─┐         ┌────────┐            ┌────────┐
       └───────┘ └─submit─►│ Review ├──approve──►│ Merged ├─────►◉
              ▲            └┬───────┘            └────────┘
              └───reject────┘
```

### Gantt chart

A bar per task, with a dotted line up from each date.
Tasks done, active and critical have a [role](#colours) each, so you can give them their own colours.

```text
Build        ┊                 ┊                 ┊                 ┊
  Design     ██████████████████┊                 ┊                 ┊
  Code       ┊                 ██████████████████████████████▉     ┊
  Fix bugs   ┊                 ┊                 ┊           ▕████████████▊
Ship         ┊                 ┊                 ┊                 ┊
  Write docs ┊                 ┊                 ████████████████████▋
  Release    ┊                 ┊                 ┊                 ┊      ▕█████
             └─────────────────┴─────────────────┴─────────────────┴────────────
           Mar 02            Mar 09            Mar 16            Mar 23
```

### Git graph

A line per branch, with commits, tags, merges and cherry-picks.
The branches of a git graph and of a mindmap are numbered, so you can give each its own [colour](#colours).

```text
                                    [v1.0]
main   ●─────┬───────────────●─────┬◉
       init  │               typo  │
             │                     │
login        └●──────●─────────────┘
              form   tests
```

### Mindmap

An outline, each topic under its parent.

```text
Trip to Lisbon
├── Before
│   ├── Book the train
│   └── Read about the city
├── There
│   ├── Walk
│   │   ├── Alfama
│   │   └── Belem
│   └── Eat
└── After
    └── Sort the photos
```

### User journey

A row per task, with its score out of 5 and its actors.

```text
            My working day

Morning                 Score  Actors
  Make tea              ●●●●●  Me
  Take the train        ●●◐○○  Me

Work
  Write code            ●●●●○  Me
  Review with the team  ●●●○○  Me, Sam
```

### Pie chart

A row per slice, its bar on the scale of the largest one.
A slice too small for mermaid's pie still has its row.

```text
                Tickets of the week

Bug reports       ████████████████████  50.0%  [42]
Questions         ████████████▉         32.1%  [27]
Feature requests  ██████▎               15.5%  [13]
Security          █                      2.4%  [2]
```

### More kinds

Click one to see its drawing.

<details>
<summary><b>ER diagram</b>: entities with their attributes, and crow's feet for how many</summary>

```text
┌──────────────────┐             ┌──────────────────┐
│     CUSTOMER     │┼┼─places──o<│      ORDER       │
├──────────────────┤             ├──────────────────┤
│ int     id    PK │             │ int   id      PK │
│ string  name     │             │ date  placed     │
└──────────────────┘             └──────────────────┘
```

</details>

<details>
<summary><b>Timeline</b>: periods side by side, their events below</summary>

```text
              Releases

2025 ───────────────────  2026 ──────
╭─────────╮  ╭─────────╮  ╭─────────╮
│  March  │  │  June   │  │ January │
╰────┬────╯  ╰────┬────╯  ╰────┬────╯
─────┼────────────┼────────────┼────►
     ╎            ╎            ╎
First beta   Public beta  Version 1.0

             1000 users
```

</details>

<details>
<summary><b>Block diagram</b>: blocks on the grid the source sets</summary>

```text
┌───────┐    ┌────────┐    ┌─────┐
│  Web  │    │ Mobile │    │ CLI │
└───────┘    └────────┘    └─────┘

┌────────────────────────────────┐
│              API               │
└────────────────────────────────┘

┌───────┐    ┌───────────────────┐
│ Users │    │      Orders       │
└───────┘    └───────────────────┘
```

</details>

<details>
<summary><b>Architecture diagram</b>: services and groups, joined on the sides the source names</summary>

```text
                      ╭─ [cloud] Cloud ────────────────────╮
                      │                                    │
┌────────────┐        │ ┌──────────┐        ┌────────────┐ │
│ [internet] ├────────┼►│ [server] ├───────►│ [database] │ │
│    Web     │        │ │   API    │        │  Database  │ │
└────────────┘        │ └──────────┘        └────────────┘ │
                      │                                    │
                      ╰────────────────────────────────────╯
```

</details>

<details>
<summary><b>Requirement diagram</b>: requirements and elements with their fields, and named relations</summary>

```text
                                    ┌─────────────────┐
┌────────────────┐                  │ <<Requirement>> │
│  <<Element>>   ├╌╌<<satisfies>>╌╌►│    safe_stop    │
│     brake      │                  ├─────────────────┤
├────────────────┤                  │ ID: 1           │
│ Type: firmware │                  │ Risk: High      │
└────────────────┘                  └─────────────────┘
```

</details>

Other kinds, such as `xychart` and `sankey`, are not drawn yet: they return `Error::Unsupported`.

### Labels, styles and links

- **Titles**: the front matter's `title` stands over the drawing, on the kinds mermaid shows it on.
- **Text styles**: `<b>`, `<i>`, `<s>`, `<u>`, `**bold**` and `*italic*` where mermaid shows them so, and `<code>` as a [role](#colours).
- **Icons**: Font Awesome icons (`fa:fa-check`, `fa:fa-user`…) are drawn as symbols (`✓`, `☻`).
- **Links**: `click A "https://…"` gives the cells of node `A` the URL, for you to write as a terminal hyperlink.
- **Mermaid styles**: `classDef`, `class`, `cssClass`, `:::`, `style` and `linkStyle` set colours, heavy lines (`┏━┓`) and dashed lines (`╌ ╎`).
  They work in flowcharts and in state, class, ER, requirement and block diagrams.
  On a subgraph or a composite state, only the frame and its title are coloured, and the title keeps your own colour when the source also asks for a fill.
  In a sequence diagram, `rect` and `box` fill their area with their colour.

## How it compares

Mean score out of 100 at 80 columns, on mermaid's own test diagrams of each kind.
The best score of each kind is in bold.

| Kind | vt-mermaid | mermaid 13 | termaid | mermaid-text |
|---|--:|--:|--:|--:|
| Flowchart | **95.7** | 94.4 | 94.5 | 77.6 |
| Sequence | **99.0** | 93.5 | 86.0 | 40.9 |
| State | **99.2** | 98.0 | 83.6 | 61.6 |
| Class | **98.5** | 96.1 | 84.2 | 21.1 |
| ER | **99.6** | 98.3 | 86.0 | 46.8 |
| Block | **99.6** | 97.2 | 97.0 | 93.2 |
| Architecture | **97.0** | 94.9 | 82.8 | 52.5 |
| Requirement | **99.6** | 96.0 | 0.0 | 68.3 |
| Mindmap | **100.0** | 99.4 | 87.5 | 89.5 |
| Journey | **100.0** | 97.1 | 86.0 | 52.4 |
| Timeline | **100.0** | 99.3 | 98.0 | 82.9 |
| Git graph | **99.1** | 95.2 | 87.1 | 56.4 |
| Gantt | **100.0** | **100.0** | 83.9 | 35.2 |
| Pie | **100.0** | **100.0** | 99.5 | 75.5 |

**The score is our own**, so read it as a guide, not a verdict.
It counts what can be read in the text: labels found, width kept, arrow heads right, few crossings.
A kind a tool does not draw scores 0.
[`docs/comparison.md`](https://github.com/vmeyet/vt-mermaid/blob/main/docs/comparison.md) has the exact rules, the versions, drawings side by side and our known weak spots.
It also has beautiful-mermaid and mermaid-ascii, which draw five and three of these kinds.

## In Claude Code

The [Claude Code mod](https://github.com/vmeyet/vt-mermaid/blob/main/claude-plugin/README.md) draws the ` ```mermaid ` blocks of Claude's replies in your terminal, in your theme's colours.
At the prompt of a Claude Code session:

```text
/plugin marketplace add vmeyet/claude-plugins
/plugin install vt-mermaid@vmeyet
```

## Settings

`render(source, max_width)` uses the defaults.
`render_with(source, settings)` takes `Settings`:

```rust
use vt_mermaid::{LongWords, Settings, Styles};

let settings = Settings::new(60).long_words(LongWords::Cut).styles(Styles::Ignored);
let drawn = vt_mermaid::render_with("flowchart LR\n  A[Push] --> B[Deploy]", settings);
assert!(drawn.is_ok());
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
| `Series(n)` | A branch of a git graph or of a mindmap, a section of a timeline or of a journey, an actor of a journey, a pie chart's bar |
| `Plain` | Empty cells |

- `Series(n)` lets you give each branch, section, actor or slice a colour of its own, as mermaid does.
  `n` counts from 0 in the order drawn, and starts over after as many as mermaid has colours for, such as 8 git branches.
  It is always under `Role::MAX_SERIES` (12); with fewer colours, take `n` modulo their count.
  If you want no colours for them, draw `Series` as you draw `Label`: it holds names as well as lines.
- Where `fill` is set and `colour` is not, draw black or white, whichever reads better on the fill: your palette may not.
- `Grid` only helps reading the axis: give it a colour fainter than `Edge`, or the same one.
- `Role` may get new variants, so end your `match` with a default text colour.

This prints a diagram with one ANSI colour per role:

```rust
use vt_mermaid::{GlyphSet, Role};

fn ansi(role: Role) -> &'static str {
    match role {
        Role::Node => "35",
        Role::Edge | Role::Grid => "90",
        Role::Label => "97",
        Role::Group => "34",
        Role::Done => "32",
        Role::Active => "33",
        Role::Critical => "31",
        Role::Series(n) => ["36", "33", "32", "35", "34", "31"][usize::from(n) % 6],
        _ => "39",
    }
}

fn main() -> Result<(), vt_mermaid::Error> {
    let canvas = vt_mermaid::render("flowchart LR\n  A[Push] --> B[Deploy]", 80)?;
    for row in canvas.rows(GlyphSet::Unicode) {
        for run in row {
            print!("\x1b[{}m{}\x1b[0m", ansi(run.role.role), run.text);
        }
        println!();
    }
    Ok(())
}
```

## Errors and limits

Mermaid source is untrusted input, so every size has a limit, checked before the work starts.
[`Error`](https://docs.rs/vt-mermaid/latest/vt_mermaid/enum.Error.html) names each thing that can go wrong, and `Error::is_limit` tells a limit from the rest.
When no layout fits your width you get `Error::TooWide` with the width it needs, so you can try again wider or show the source.

Text in a drawing or in an error comes from the source: clean it as you would any untrusted text before you print it.
The [API docs](https://docs.rs/vt-mermaid/latest/vt_mermaid/index.html#untrusted-input) say what is checked and what is left to you.

## Learn more

| Page | What it says |
|---|---|
| [API docs](https://docs.rs/vt-mermaid/latest/vt_mermaid/index.html) | Every setting, role, error and limit |
| [`docs/comparison.md`](https://github.com/vmeyet/vt-mermaid/blob/main/docs/comparison.md) | vt-mermaid and five other tools on mermaid's test diagrams |
| [`ARCHITECTURE.md`](https://github.com/vmeyet/vt-mermaid/blob/main/ARCHITECTURE.md) | How it works inside, why, and where it differs from mermaid |
| [`AGENTS.md`](https://github.com/vmeyet/vt-mermaid/blob/main/AGENTS.md) | How to work on the code |

vt-mermaid draws on [vt-canvas](https://crates.io/crates/vt-canvas), a grid of styled cells with lines, boxes and junctions.

## License

MIT.
The test inputs taken from mermaid are © Knut Sveidqvist and the mermaid contributors, under the MIT license in [`corpus/LICENSE-mermaid`](https://github.com/vmeyet/vt-mermaid/blob/main/corpus/LICENSE-mermaid).
