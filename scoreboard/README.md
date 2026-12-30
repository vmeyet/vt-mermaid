# Scoreboard

vt-mermaid's flowcharts, sequence, state, class, ER, block, architecture and requirement diagrams, mindmaps, user journeys, timelines, git graphs, gantt charts and pie charts measured against the other text renderers of Mermaid, on every diagram of those kinds in the [corpus](../corpus/README.md).
A PR that changes the drawing reruns it and commits the results, so the diff says whether it got better or worse, and against whom.
The latest full run is written up in [`docs/comparison.md`](../docs/comparison.md).

- [Run](#run)
- [Tools](#tools)
- [Metrics](#metrics)
- [Results](#results)

## Run

```sh
scoreboard/install.sh                                                      # once: the competitors, outside the repo
cargo run --release --example scoreboard                                   # every flowchart, every tool, about 4 minutes
cargo run --release --example scoreboard -- --kind sequence                # every sequence diagram, about 20 seconds
cargo run --release --example scoreboard -- --markdown docs/comparison.md  # every kind, then the comparison page
```

| Option | Does |
|---|---|
| `--kind <kind>` | Measures `sequence`, `state`, `class`, `er`, `block`, `architecture`, `requirement`, `mindmap`, `journey`, `timeline`, `git`, `gantt` or `pie` diagrams instead of flowcharts; results go to `results/<kind>/`, the gallery to `target/scoreboard/gallery-<kind>.html` |
| `--tools <a,b>` | Runs only those tools; the others keep their last results, read back from `results/inputs/` |
| `--sample <n>` | Runs one input in n, for a quick look; the summary says it is a sample |
| `--gallery <file.html>` | Writes the gallery there, by default `target/scoreboard/gallery.html` |
| `--markdown <file.md>` | Runs every kind, then the kinds only other tools draw, times vt-mermaid alone, and writes the comparison page; takes no `--kind`, `--sample` or `--gallery` |

- State diagrams take about 30 seconds; sequence, class and ER diagrams about 20 seconds each, block, architecture and requirement diagrams, mindmaps, user journeys, timelines, git graphs, gantt charts and pie charts about 10.
- It never runs from `cargo test` and never touches the network; only `install.sh` downloads.

## Tools

| Tool | Version | How it runs |
|---|---|---|
| vt-mermaid | this commit | In-process, in a child of the runner |
| [mermaid-text](https://crates.io/crates/mermaid-text) | 0.58.0 | In-process, in a child of the runner; a dev-dependency |
| [mermaid-ascii](https://github.com/AlexanderGrooff/mermaid-ascii) | 1.6.2 | The release binary, `--max-width <width>`; its sha256 is checked |
| [beautiful-mermaid](https://github.com/lukilabs/beautiful-mermaid) | 1.1.3 | `renderMermaidASCII` in Node through [`beautiful-mermaid.mjs`](beautiful-mermaid.mjs); `node/package-lock.json` pins it |
| [termaid](https://github.com/fasouto/termaid) | 0.14.1 | Its command line, `--width <width>`, in a Python virtual environment; [`python/requirements.txt`](python/requirements.txt) pins it with its sha256 |
| [mermaid](https://github.com/mermaid-js/mermaid) | 13.0.0 | `mermaid.render` with `format: 'ascii'` and `ascii.maxWidth` in Node through [`mermaid.mjs`](mermaid.mjs), what its command line calls; `node/package-lock.json` pins it |

- `install.sh` puts mermaid-ascii, beautiful-mermaid, mermaid and termaid in `$XDG_CACHE_HOME/vt-scoreboard` (`~/.cache/vt-scoreboard` by default, `VT_SCOREBOARD_CACHE` overrides it).
  A tool not installed is skipped and keeps its last results.
- Every tool runs in a child process with a 10 second deadline per input, so a hang is killed and a crash is told apart from a refusal.
- mermaid-text, mermaid-ascii and beautiful-mermaid get the source without its front matter (`---` … `---`), which they refuse; vt-mermaid, termaid and mermaid get it whole.
- termaid exits 1 both when it refuses and when its renderer throws, which it catches and prints as `Error rendering diagram: …`; that message or a Python traceback is a crash, any other failure a refusal, such as `Input produced no renderable diagram.` for a syntax it does not read.
  Its one stated limit, a block diagram too large to draw, comes out the same way and would count as a crash; no input of the corpus reaches it.
- termaid draws past `--width` when it cannot fit, with a warning, so such a drawing counts as rendered and not fitting; mermaid does the same.
- mermaid is asked for its Unicode glyphs, its default and the richer of its two sets: the ASCII one draws every corner, tee and crossing as `+`.
- mermaid refuses with a `MermaidError`; one coded `INTERNAL`, or any other throw, is a crash.
  On the corpus it draws the same text twice and never crashes.
- mermaid 13 is held to what mermaid 12.4.1 reads, as every tool is, though its parsers differ on purpose on some inputs.
  Searching the corpus for the differences it records found none that changes a label or an arrowhead counted here; the two readings were not compared input by input.
  Up to 25 flowcharts lose it labels all the same: it folds a subgraph marked `view: collapsed`, whose hidden nodes the oracle still lists.
  It refuses 8 flowcharts of over 50 000 characters that the oracle, which lifts that limit, accepts, and draws 4 the oracle refuses, which have no score.
- mermaid-ascii only reads edge labels written `-->|label|`; a `-- label -->` edge counts against it, as it would for a user.
- mermaid-ascii draws no state or class diagram, so it refuses all of them, and the table of inputs every tool drew leaves it out.
- mermaid-text 0.58.0 does not always draw the same thing twice: a handful of flowcharts with subgraphs change between runs.
  A PR that only touches vt-mermaid runs `--tools vt-mermaid`, so the competitors' results stay as committed.
- D2 is not Mermaid, so it is not on the board; it remains the visual bar to judge the gallery by.

## Metrics

Every metric but the exact ones is read from the tool's text output, the same way for every tool, at 80 and 100 columns.
What a drawing must show comes from the oracle's level B results: what mermaid itself makes of the input.

| Metric | Definition | Proxy? |
|---|---|---|
| Rendered | Exit 0 with a non-blank drawing | No |
| Refused | The tool declined: a parse error, a limit, too wide for `--max-width` when the tool refuses rather than overflows, or nothing drawn | No |
| Crashed | Killed by a signal, a Rust panic (exit 101), a Go `panic:` or `fatal error:`, any Node throw that is not a plain `Error`, or a Python exception termaid did not stop | Partly: the line between a refusal and a crash is each tool's own |
| Timed out | Still running at the 10 second deadline | No |
| Width, rows, area | Display columns of the widest row, rows, their product; trailing spaces and blank rows above and below are left out | No |
| Fits | Width at most the columns asked for | No |
| Node labels, edge labels | A label is present when every word of it appears somewhere in the output, whole or wrapped after one of its hyphens, markup removed from both the same way for every tool; the table averages the share found per input | Yes: words can match elsewhere, and a label cut with `⋯` counts as missing |
| Arrows right | Arrowhead glyphs (`►▶▸▷→◄◀◂◁←▲▴△↑▼▾▽↓`), and one more for each edge sharing an arrowhead or counted on its line, equal the oracle's arrowheads; see [Heads that are no arrow](#heads-that-are-no-arrow) | Yes: see [Lines followed](#lines-followed) |
| Crossings | `┼`-like glyphs, those where a trunk parts or gathers both ways left out | Yes: an edge through a group frame draws one too; see [Lines followed](#lines-followed) |
| Bends | Corner glyphs left once every closed rectangle's four corners are taken out | Yes: merged edges and odd shapes miscount |
| Score | See [Score](#score) | Yes: a weighting, made to rank, not to judge |
| Median ms, p95 ms | Wall time of the child process over every input, start-up included: Node and ELK add about half a second to beautiful-mermaid, Python about 60 ms to termaid | Noisy: the runs share all cores |

### Score

Each input scores 0 when not rendered, else, rounded to a whole number:

- 50 × the share of labels found, node and edge labels together (full when the oracle expects none);
- 20 if it fits;
- 15 × how close the arrowheads are to the oracle's: 1 − min(|drawn − expected|, e) ÷ e, with e = max(expected, 1);
- 15 ÷ (1 + crossings).

The mean is only over inputs whose oracle meaning has a node label, which leaves out 21 flowcharts made only of shapes mermaid draws bare.

### What each kind counts

| Kind | Oracle meanings | Node labels | Edge labels | Arrowheads |
|---|---|---|---|---|
| Flowchart | [`flowchart.json`](../oracle/results/flowchart.json), 1344 of 1370 | Node texts, but for the shapes mermaid draws without one: start, stop, fork, choice, hourglass, bolt, junction, summary and anchor | Edge texts | One per `-->`, two per `<-->`, none for open, circle or cross ends |
| Sequence | [`sequence.json`](../oracle/results/sequence.json), 386 of 394 | Participants | Messages and notes; a block's text is left out, as each tool draws blocks its own way | One per message, two for a two-way one, none for an open (`->`) or crossed (`-x`) end; the half heads `⇀ ⇁ ↼ ↽` and a `)` or `(` ending a line are heads too, and none is shared |
| State | [`state.json`](../oracle/results/state.json), 284 of 287 | A state's label and descriptions, a composite state's title, a note's text; a start or end dot, a fork, a join and a choice show none | Transition labels | One per transition; transitions merged into one line before an end dot count one, the dot being no rectangle the line could end on |
| Class | [`class.json`](../oracle/results/class.json), 324 of 381 | Each class's name, each member's name, parameters and return type (a generic's `~` read as a space, as tools draw `<T>`), and the notes | A relation's label and the texts at its ends | One per end with a relation type, read from arrowheads and the triangles and diamonds class relations end on (`▵ ▹ ▻ ▿ ◃ ◅ ⬥ ⬦ ◆ ◇ ♦ ♢ ◊`); a lollipop drawn `o` is not read |
| ER | [`er.json`](../oracle/results/er.json), 320 of 323 | Each entity's alias, else its name, and each attribute's type, name, keys and comment | Relationship roles | None counted, as every tool draws a crow's foot its own way, so every drawing has its arrows right |
| Block | [`block.json`](../oracle/results/block.json), 121 of 121 | Each block's label, a composite's included; a space shows none, and a block arrow's `&nbsp;` padding is a space | Edge labels | One per pointed end, two for `<-->`, none for open, circle or cross ends; a head a block arrow draws in its own side is not read |
| Architecture | [`architecture.json`](../oracle/results/architecture.json), 50 of 58 | Each service's title, else its id, and each group's title; a junction shows none | Edge titles | One per end with an arrow |
| Requirement | [`requirement.json`](../oracle/results/requirement.json), 189 of 190 | Each requirement's name, id and text, and each element's name, type and document; a requirement's type, risk and verification are left out, as each tool words them its own way | Relation types | One per relation but `contains`, which mermaid draws from a crossed circle without a head |
| Mindmap | [`mindmap.json`](../oracle/results/mindmap.json), 93 of 95 | Each topic's text; its icon is left out, as tools draw it, write its name or drop it | None, as a branch has no label | None counted, as mermaid draws a branch without a head, so every drawing has its arrows right |
| Journey | [`journey.json`](../oracle/results/journey.json), 24 of 24 | Each task's name and the section it is in; a section without a task shows none, as mermaid draws none, and a score neither, as mermaid draws a face for it | Actors, each once, as a tool may name them in a key | None counted, as a task has no link, so every drawing has its arrows right |
| Timeline | [`timeline.json`](../oracle/results/timeline.json), 55 of 55 | Each section's title and each period; once there are sections, a period written before the first shows none, as mermaid draws none | Events | None counted, as a timeline has no edge, so every drawing has its arrows right |
| Git graph | [`git.json`](../oracle/results/git.json), 234 of 258 | Each branch's name, each commit id the source writes, and each tag; an id mermaid makes up is random, so it shows none | None, as a link has no label | None counted, as mermaid draws a link without a head, so every drawing has its arrows right |
| Gantt | [`gantt.json`](../oracle/results/gantt.json), 75 of 75 | Each section's title and each task's name | None, as a task has no link | None counted, as a gantt chart has no edge, so every drawing has its arrows right |
| Pie | [`pie.json`](../oracle/results/pie.json), 63 of 66 | Each slice's label, one too small for mermaid's pie included, as its legend names it; a percentage is left out, as mermaid gives those slices none and each tool rounds its own way | Each slice's value where the source says `showData`, as mermaid's legend writes it | None counted, as a pie chart has no edge, so every drawing has its arrows right |

- The inputs without a meaning are those mermaid itself rejects.
- In ER diagrams a crossing glyph counts only where lines join it on its four sides, as a crow's foot draws its bars as `┼` across a line.
- In timelines no crossing is counted, for every tool alike: a crossing is two edges crossing, and a timeline has no edges, so a `┼` there is where a period meets the axis.
  Every timeline drawing gets the 15 crossing points, as every ER drawing gets the 15 arrowhead points.
- Sequence diagrams count no crossing either: messages are all level, so a `┼` is a message or a frame meeting a lifeline.
- Gantt charts count no crossing either, for the same reason: a task has no edge, so a `┼` could only be where two parts of the chart meet.
- Mindmaps count no crossing either: a mindmap is a tree, whose branches never need to cross, and no tool draws a `┼` in one.
  A mindmap's score says whether its topics are all there and it fits, not whether a reader can tell each topic's parent.
  Eight of the 93 are one line starting with `mindmap-node`, which mermaid reads as a topic named `-node …`; mermaid-text and termaid refuse them, and the table of inputs every tool drew leaves them out.
- User journeys count no crossing either: a task has no edge.
  A journey's score says whether its tasks and actors are all there and it fits, not whether a reader can tell each task's score or who took part in it.
  Three of the 24 have no task, so no score.
- Pie charts count no crossing either: a slice has no edge.
  A pie chart's score says whether its slices are all there and it fits, not whether a reader can compare them.
  Ten of the 63 have no slice, so no score.
- In git graphs every `┼` counts, as in flowcharts: a link from one lane to another that runs over a lane between them crosses it.
- vt-mermaid has no exact measures of a sequence diagram: its rows are read from the text like every other tool's.
- The front matter's title is one more node label, of every tool alike, on each kind mermaid draws it over: all but block and architecture.
  It is not expected over a diagram without a node label, nor where a `title` statement is drawn instead, which is not counted.
  mermaid-text, mermaid-ascii and beautiful-mermaid refuse a front matter, so they never show it.

### Markup

- `<br>`, `<br/>` and `<br />` are a space.
- A tag (`<` with a letter or `/`, up to `>`) goes, as the oracle's sanitised labels drop it; so do `*`, `_` and backticks, as Markdown emphasis.
- In a class diagram a drawing's `<` and `>` are spaces instead, as they hold a generic's type: `List~int~` is drawn `List<int>`.
  So they are in a requirement diagram, as they hold a type: `<<contains>>`.
- A Font Awesome icon (`fa:fa-car`) is no word of a label, as mermaid draws an icon there.
- The oracle's escaped characters (`&lt;`, `&amp;`…) are read back; a tool's are not, as a user would see them.

### Heads that are no arrow

- In a block diagram, a head in a rectangle's own side pointing out of it, solid or hollow, is a block arrow's.
- A row that is one line cell, its head and a word (`─▷ inheritance`) is a row of a key, as mermaid 13 writes under a class diagram: it counts in the drawing's size, not in its labels, arrowheads or lines.

### Lines followed

Three counts follow the lines from glyph to glyph ([`lines.rs`](lines.rs)), the same way for every tool, since glyphs alone miscount merged edges.
Lines joined end to end are one network; a `┼` joins only the cells it lies between, and the sides of a closed rectangle, a node or a frame, end a line.
A rectangle may be drawn with double or heavy corners (`╒ ╓ ┎`), a `◇`, `<` or `>` in its sides, or a head pointing out of them.

- Shared arrowheads: a network with an arrowhead counts an arrow for each end it has on a rectangle's side beyond its arrowheads, so a fan-in merged into one line counts one per edge.
  A line that ends only on rectangles and crosses a line with an arrowhead gathers into it: each of its ends counts one more.
- Counted edges: vt-mermaid draws edges that repeat as one line with their count, `──×4──►`, after their label when they have one, `──read ×4──►`, so a `×` and digits on a line, or beside it, count its arrowheads that many times ([`counts.rs`](counts.rs)).
  A label drawn once stands for every edge that has it, counted or not, of every tool alike.
  The count is no label the oracle expects, so it adds nothing to the labels found.
- Trunk crossings: a `┼` is not a crossing when the line across it leads only to arrowheads, two or more (a trunk parting both ways), or gathers as above.
- Where it is wrong: a line cut by its label, by a frame's title or ending on a shape that is no rectangle is followed no further, so its edges count as before.
  An open link (`---`) or a `<-->` edge crossing an arrow edge reads as a trunk.
  A tool that draws a line onto a frame's side gets an arrow too many.

The second table per width compares layout only where it can: on the inputs every tool drew.

### vt-mermaid's exact measures

vt-mermaid also measures its flowcharts, state, class, ER, block, architecture and requirement diagrams from their own geometry (`vt_mermaid::measure`, behind the `measure` feature).
Set beside the glyph counts in the same table, they show how far the proxies are off.

| Metric | Definition |
|---|---|
| Crossings | Cells one edge route runs straight through sideways and another up or down; routes sharing a trunk run the same way there, so they never count |
| Bends | Turns along every route, its ends left out, a turn the routes of a trunk share counted once |
| Edge cells | Cells the routes cover, a cell they share counted once |
| Cells beside a node | Cells a route runs straight through right beside the border of a node it does not join |
| Violations | Level C invariants broken: a label not drawn whole or with no room, an edge not joining both ends or running through a node, overlaps, a node outside its group |

## Results

| File | Holds |
|---|---|
| [`results/summary.md`](results/summary.md) | The flowchart tables |
| [`sequence`](results/sequence/summary.md), [`state`](results/state/summary.md), [`class`](results/class/summary.md), [`er`](results/er/summary.md), [`block`](results/block/summary.md), [`architecture`](results/architecture/summary.md), [`requirement`](results/requirement/summary.md), [`mindmap`](results/mindmap/summary.md), [`journey`](results/journey/summary.md), [`timeline`](results/timeline/summary.md), [`git`](results/git/summary.md), [`gantt`](results/gantt/summary.md), [`pie`](results/pie/summary.md) summaries | The same for each kind |
| `results/inputs/`, `results/<kind>/inputs/` | One JSON file per input: the oracle's counts and each tool's metrics per width, one line each |
| [`docs/comparison.md`](../docs/comparison.md) | Every kind on one page, with speed, agreement with mermaid and drawings side by side |

- Times are left out of the per-input files, so a rerun on the same code changes nothing but mermaid-text's unstable inputs.
- The gallery is not committed: about 15 MB, past what belongs in git.
  It shows per input the source, then each tool's drawing side by side with its metrics, sortable by how far vt-mermaid's score is below the best competitor's.
