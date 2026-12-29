# How vt-mermaid compares

vt-mermaid and four other tools that draw Mermaid as text, run on every flowchart, every sequence, state, class, ER, block, architecture and requirement diagram, every timeline, every git graph and every gantt chart in mermaid's own test [corpus](../corpus/README.md).
This page is written by the [scoreboard](../scoreboard/README.md) from one run: do not edit it by hand.
The run was on 2026-12-29, took 6 minutes, on Apple M5 (10 cores) with macOS 27.0.1.

- [At a glance](#at-a-glance)
- [It's our own metric: here are its rules](#its-our-own-metric-here-are-its-rules)
- [Agreement with mermaid](#agreement-with-mermaid)
- [Speed](#speed)
- [Side by side](#side-by-side)
- [Kinds other tools draw that we don't yet](#kinds-other-tools-draw-that-we-dont-yet)
- [Known weak spots](#known-weak-spots)
- [Details per kind](#details-per-kind)
- [Tools and machine](#tools-and-machine)
- [Reproduce](#reproduce)

## At a glance

Mean score out of 100 per diagram kind, higher is better.
The [rules](#its-our-own-metric-here-are-its-rules) say what it counts; a refusal scores 0.

### 80 columns

| Tool | Flowchart | Sequence | State | Class | ER | Block | Architecture | Requirement | Timeline | Git graph | Gantt |
|---|--:|--:|--:|--:|--:|--:|--:|--:|--:|--:|--:|
| vt-mermaid 0.6.1 | 95.6 | 99.0 | 99.2 | 98.6 | 99.6 | 99.6 | 97.0 | 99.6 | 100.0 | 99.1 | 95.2 |
| mermaid-text 0.58.0 | 80.9 | 40.8 | 62.3 | 21.2 | 47.7 | 93.2 | 52.5 | 68.0 | 82.9 | 56.4 | 35.2 |
| mermaid-ascii 1.6.2 | 75.1 | 52.3 | 0.0 | 0.0 | 80.5 | 0.0 | 0.0 | 0.0 | 0.0 | 0.0 | 0.0 |
| beautiful-mermaid 1.1.3 | 60.7 | 65.3 | 79.7 | 74.9 | 73.2 | 0.0 | 0.0 | 0.0 | 0.0 | 0.0 | 0.0 |
| termaid 0.14.1 | 94.7 | 85.7 | 83.1 | 83.9 | 85.5 | 97.0 | 82.8 | 0.0 | 98.0 | 87.1 | 83.9 |

### 100 columns

| Tool | Flowchart | Sequence | State | Class | ER | Block | Architecture | Requirement | Timeline | Git graph | Gantt |
|---|--:|--:|--:|--:|--:|--:|--:|--:|--:|--:|--:|
| vt-mermaid 0.6.1 | 95.6 | 99.7 | 99.1 | 98.6 | 99.6 | 99.6 | 97.0 | 99.3 | 100.0 | 99.1 | 95.5 |
| mermaid-text 0.58.0 | 84.8 | 44.1 | 66.7 | 22.7 | 45.2 | 93.2 | 54.9 | 68.0 | 82.9 | 56.4 | 41.2 |
| mermaid-ascii 1.6.2 | 76.1 | 52.4 | 0.0 | 0.0 | 82.5 | 0.0 | 0.0 | 0.0 | 0.0 | 0.0 | 0.0 |
| beautiful-mermaid 1.1.3 | 61.0 | 66.0 | 80.6 | 75.8 | 73.2 | 0.0 | 0.0 | 0.0 | 0.0 | 0.0 | 0.0 |
| termaid 0.14.1 | 95.3 | 87.6 | 83.8 | 83.9 | 86.7 | 98.0 | 82.8 | 0.0 | 98.0 | 88.0 | 98.5 |

## It's our own metric: here are its rules

We wrote this score while building vt-mermaid, so it rewards what we chose to care about.
Read it as a ranking aid, not a verdict.
Every tool's text output is read by the same code ([`metrics.rs`](../scoreboard/metrics.rs), [`lines.rs`](../scoreboard/lines.rs)), at 80 and 100 columns.
What a drawing must show comes from what mermaid.js 12.3.0 itself makes of the input ([oracle](../oracle/README.md)).

Each input scores from 0 to 100, rounded to a whole number:

| Part | Points | Read from the text |
|---|---|---|
| Labels | 50 × the share found | Node and edge labels together. A label is found when every word of it appears somewhere in the drawing, markup removed. Full points when mermaid expects no label. |
| Fits | 20 or 0 | The widest row is at most the columns asked for. |
| Arrowheads | 15 × (1 − min(\|drawn − expected\|, e) ÷ e), with e = max(expected, 1) | Arrowhead glyphs, plus one per edge merged into a shared head. Class diagrams count triangles and diamonds too. ER diagrams, timelines, git graphs and gantt charts count none, so every drawing of them gets these 15 points. |
| Crossings | 15 ÷ (1 + crossings) | `┼`-like glyphs, without those where merged edges part or gather. In ER diagrams only a `┼` joined on all four sides, as crow's feet use `┼` as a bar. Timelines and gantt charts count none, for every tool: they have no edges to cross, so a `┼` there is where two of their parts meet. |

- A refusal, a crash or a timeout scores 0.
- The mean is over the inputs where mermaid's meaning has at least one node: 905 of 946 flowcharts, 386 of 394 sequence diagrams, 268 of 279 state diagrams, 313 of 372 class diagrams, 310 of 315 ER diagrams, 121 of 121 block diagrams, 39 of 58 architecture diagrams, 186 of 186 requirement diagrams, 55 of 55 timelines, 234 of 258 git graphs, 67 of 75 gantt charts.
- It does not judge how easy a drawing is to follow, nor its size: the per-kind summaries count rows, area and bends on the inputs every tool drew.
- Words can match elsewhere in the drawing, and a label cut short with `⋯` counts as missing.
- Glyph counts are proxies; vt-mermaid's exact geometry, in the same summaries, shows how far off they are.
- mermaid-text, mermaid-ascii and beautiful-mermaid get the source without its front matter (`---` … `---`), which they refuse; termaid gets it whole, as vt-mermaid does.
- The full rules are in the [scoreboard's metrics](../scoreboard/README.md#metrics).

## Agreement with mermaid

vt-mermaid's parsers are mermaid 12.3.0's, rewritten by hand.
Two levels are checked against mermaid.js on the corpus:

- Level A, the verdict: `render` refuses a source as `Invalid` exactly when mermaid refuses it.
  Measured by this run through `render`, at 100 columns.
  An input over a size or count limit (`TooLong`, `TooManyNodes`…) stops being read before its verdict is known, so it is not judged.
- Level B, the meaning: on every input both accept, the same nodes, edges, labels and groups.
  Checked by the crate's tests (`src/<kind>/parse/agreement.rs`), which fail on any difference, not by this run.

| Kind | Inputs | mermaid accepts | Read whole | Level A: same verdict | Level B: inputs compared |
|---|--:|--:|--:|--:|--:|
| Flowchart | 946 | 925 | 933 | 933 of 933 | 925 |
| Sequence | 394 | 386 | 394 | 394 of 394 | 386 |
| State | 279 | 276 | 279 | 279 of 279 | 276 |
| Class | 372 | 315 | 372 | 372 of 372 | 315 |
| ER | 315 | 312 | 315 | 315 of 315 | 312 |
| Block | 121 | 121 | 121 | 121 of 121 | 121 |
| Architecture | 58 | 50 | 58 | 58 of 58 | 50 |
| Requirement | 186 | 186 | 186 | 186 of 186 | 186 |
| Timeline | 55 | 55 | 55 | 55 of 55 | 55 |
| Git graph | 258 | 234 | 258 | 258 of 258 | 234 |
| Gantt | 75 | 75 | 75 | 72 of 75 | 75 |

## Speed

### The library alone

`render` timed in-process at 100 columns, one input at a time, with nothing else running.
An input under 50 ms is timed 5 times and the fastest run kept.
The last column is what `render` returned; the [README](../README.md#errors-and-limits) explains each error.
`empty` is a diagram mermaid accepts but finds nothing to draw in, such as a header alone; the scoreboard counts it as refused.

| Kind | Inputs | Median | p95 | Slowest | Returned |
|---|--:|--:|--:|--:|--:|
| Flowchart | 946 | 21 µs | 664 µs | 38.6 ms | drawn 898, Invalid 20, empty 15, TooLong 8, TooManyNodes 3, TooManyEdges 2 |
| Sequence | 394 | 12 µs | 265 µs | 656 µs | drawn 386, Invalid 8 |
| State | 279 | 32 µs | 173 µs | 3.2 ms | drawn 269, empty 7, Invalid 3 |
| Class | 372 | 15 µs | 168 µs | 568 µs | drawn 313, Invalid 57, empty 2 |
| ER | 315 | 27 µs | 171 µs | 224 µs | drawn 312, Invalid 3 |
| Block | 121 | 8 µs | 23 µs | 91 µs | drawn 121 |
| Architecture | 58 | 13 µs | 236 µs | 2.8 ms | drawn 48, Invalid 8, empty 2 |
| Requirement | 186 | 30 µs | 272 µs | 380 µs | drawn 186 |
| Timeline | 55 | 15 µs | 36 µs | 87 µs | drawn 55 |
| Git graph | 258 | 7 µs | 21 µs | 30 µs | drawn 234, Invalid 24 |
| Gantt | 75 | 16 µs | 49 µs | 61 µs | drawn 69, Invalid 3, empty 3 |

### Every tool, start-up included

Wall time of one child process per input at 80 columns, as median / p95 / slowest in milliseconds.
The runs share all cores, and start-up counts: Node starts again for every input of beautiful-mermaid, Python for every input of termaid.
Only the order of magnitude means something here.

| Tool | Flowchart | Sequence | State | Class | ER | Block | Architecture | Requirement | Timeline | Git graph | Gantt |
|---|--:|--:|--:|--:|--:|--:|--:|--:|--:|--:|--:|
| vt-mermaid | 7 / 11 / 57 | 8 / 16 / 33 | 8 / 13 / 29 | 8 / 11 / 117 | 8 / 12 / 25 | 8 / 10 / 15 | 8 / 15 / 16 | 8 / 11 / 12 | 7 / 10 / 14 | 8 / 10 / 14 | 8 / 12 / 16 |
| mermaid-text | 7 / 11 / 10501 | 8 / 13 / 26 | 8 / 14 / 21 | 8 / 10 / 19 | 8 / 11 / 20 | 8 / 11 / 14 | 8 / 11 / 13 | 8 / 10 / 17 | 7 / 9 / 11 | 8 / 10 / 14 | 8 / 11 / 20 |
| mermaid-ascii | 15 / 31 / 10369 | 17 / 31 / 87 | 16 / 30 / 77 | 16 / 24 / 37 | 16 / 25 / 45 | 15 / 21 / 26 | 16 / 21 / 28 | 16 / 21 / 28 | 15 / 21 / 24 | 15 / 23 / 36 | 17 / 29 / 44 |
| beautiful-mermaid | 101 / 191 / 10167 | 172 / 266 / 472 | 172 / 227 / 273 | 155 / 186 / 252 | 154 / 188 / 343 | 149 / 176 / 205 | 145 / 178 / 193 | 148 / 178 / 210 | 144 / 166 / 177 | 147 / 168 / 223 | 145 / 199 / 263 |
| termaid | 71 / 137 / 10019 | 129 / 203 / 422 | 117 / 159 / 283 | 116 / 140 / 205 | 113 / 139 / 293 | 109 / 125 / 171 | 108 / 142 / 154 | 100 / 114 / 144 | 106 / 117 / 122 | 108 / 125 / 162 | 117 / 174 / 242 |

## Side by side

The opening example of three syntax pages in mermaid's docs, at 80 columns.
Each is drawn by vt-mermaid, then by the other tool with the best mean score on that kind.
They are picked by that rule, not by how they look.
On GitHub, the first block is mermaid's own drawing.

### `sequence/docs--syntax-sequenceDiagram--L12.mmd`

```mermaid
sequenceDiagram
    Alice->>John: Hello John, how are you?
    John-->>Alice: Great!
    Alice-)John: See you later!
```

**vt-mermaid 0.6.1**

```text
┌───────┐                   ┌──────┐
│ Alice │                   │ John │
└───┬───┘                   └──┬───┘
    │                          │
    │ Hello John, how are you? │
    │─────────────────────────▸│
    │                          │
    │          Great!          │
    │◂╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌│
    │                          │
    │      See you later!      │
    │─────────────────────────▸│
    │                          │
┌───┴───┐                   ┌──┴───┐
│ Alice │                   │ John │
└───────┘                   └──────┘
```

**termaid 0.14.1**

```text
 ┌─────────┐                   ┌────────┐
 │  Alice  │                   │  John  │
 └─────────┘                   └────────┘
      ┆ Hello John, how are you?    ┆
      ──────────────────────────────►
      ┆ Great!                      ┆
      ◄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄
      ┆ See you later!              ┆
      ──────────────────────────────)
      ┆                             ┆
```


### `state/docs--syntax-stateDiagram--L15.mmd`

```mermaid
---
title: Simple sample
---
stateDiagram-v2
    [*] --> Still
    Still --> [*]

    Still --> Moving
    Moving --> Still
    Moving --> Crash
    Crash --> [*]
```

**vt-mermaid 0.6.1**

```text
      ⬤
      │
      │
      ▾
  ┌───────┐
  │ Still │
  └─┬─┬───┘
    │ │ ▴
┌───┘ │ │
│     ▾ │
│ ┌─────┴──┐
│ │ Moving │
│ └───┬────┘
│     │
│     │
│     ▾
│ ┌───────┐
│ │ Crash │
│ └───┬───┘
│     │
└─────┤
      ▾
      ◉
```

**termaid 0.14.1**

```text
╭─────◯────╮
│          │
│    ●     │
│          │
╰─────◯────╯
      │
      │
      ▼
╭──────────╮
│          │
│  Still   │◄─────────────────╮
│          │                  │
╰─────┬────╯                  │
      │                       │
      │                       │
      │                       │
      │                       │
      ├───────────────╮       │
      ▼               ▼       │
╭─────◯────╮    ╭──────────╮  │
│          │    │          │  │
│    ◉     │    │  Moving  ├──╯
│          │    │          │
╰─────◯────╯    ╰─────┬────╯
                      │
                      │
                      ▼
                ╭──────────╮
                │          │
                │  Crash   │
                │          │
                ╰─────┬────╯
                      │
                      │
                      ▼
                ╭─────◯────╮
                │          │
                │    ◉     │
                │          │
                ╰─────◯────╯
```


### `er/docs--syntax-entityRelationshipDiagram--L14.mmd`

```mermaid
---
title: Order example
---
erDiagram
    CUSTOMER ||--o{ ORDER : places
    ORDER ||--|{ LINE-ITEM : contains
    CUSTOMER }|..|{ DELIVERY-ADDRESS : uses
```

**vt-mermaid 0.6.1**

```text
          ┌──────────┐
          │ CUSTOMER │
          └──────────┘
              ┼ V
              ┼ ┼
      ┌───────┘ ╎
      │       uses
   places       ╎
      o         ┼
      Ʌ         Ʌ
  ┌───────┐    ┌──────────────────┐
  │ ORDER │    │ DELIVERY-ADDRESS │
  └───────┘    └──────────────────┘
      ┼
      ┼
      │
  contains
      │
      ┼
      Ʌ
┌───────────┐
│ LINE-ITEM │
└───────────┘
```

**termaid 0.14.1**

```text
              ┌──────────────┐
              │   CUSTOMER   │
              └──────────────┘
                   │1    ┆1..*
          ┌─places─┘     └┄uses┄┐
          │                     ┆
          │0..*                 ┆1..*
  ┌──────────────┐    ┌──────────────────┐
  │    ORDER     │    │ DELIVERY-ADDRESS │
  └──────────────┘    └──────────────────┘
          │1
          └─contains──┐
                      │
                      │1..*
              ┌──────────────┐
              │  LINE-ITEM   │
              └──────────────┘
```


## Kinds other tools draw that we don't yet

vt-mermaid draws eleven kinds; for every other kind mermaid knows, `render` returns `Unsupported`.
Every corpus input of those kinds was run through each tool at 80 columns.
Drawn means the tool exited without error and printed something: the drawing was not checked against mermaid's meaning.

| Kind | Inputs | vt-mermaid | mermaid-text | mermaid-ascii | beautiful-mermaid | termaid |
|---|--:|--:|--:|--:|--:|--:|
| journey | 24 | 0 | 13 | 0 | 0 | 23 |
| kanban | 45 | 0 | 0 | 0 | 0 | 45 |
| mindmap | 89 | 0 | 81 | 0 | 0 | 81 |
| packet | 26 | 0 | 25 | 0 | 0 | 25 |
| pie | 66 | 0 | 40 | 0 | 0 | 55 |
| quadrant | 49 | 0 | 49 | 0 | 0 | 49 |
| sankey | 30 | 0 | 30 | 0 | 0 | 0 |
| swimlane | 117 | 0 | 0 | 0 | 0 | 3 |
| treemap | 52 | 0 | 0 | 0 | 0 | 43 |
| unknown | 10 | 0 | 0 | 0 | 0 | 8 |
| xychart | 118 | 0 | 27 | 0 | 68 | 57 |

No tool drew any input of: agentflow, c4, cynefin, eventmodeling, info, ishikawa, radar, railroad, tree-view, usecase, venn, wardley, zenuml.

Among the eleven kinds on the board, mermaid-ascii draws no state diagram and no class diagram and no block diagram and no architecture diagram and no requirement diagram and no timeline and no git graph and no gantt chart; beautiful-mermaid draws no block diagram and no architecture diagram and no requirement diagram and no timeline and no git graph and no gantt chart; termaid draws no requirement diagram.

## Known weak spots

Drawn by vt-mermaid at 80 columns on this run, so a fix shows here.

### ER crow's feet are cramped

Each end of a relationship takes two rows of marks, and two relationships leaving one entity put their marks side by side.
A label can sit across its own line.

```mermaid
erDiagram
  CUSTOMER ||--o{ ORDER : places
  CUSTOMER }|..|{ DELIVERY-ADDRESS : uses
```

```text
        ┌──────────┐
        │ CUSTOMER │
        └──────────┘
            ┼ V
            ┼ ┼
    ┌───────┘ ╎
    │       uses
 places       ╎
    o         ┼
    Ʌ         Ʌ
┌───────┐    ┌──────────────────┐
│ ORDER │    │ DELIVERY-ADDRESS │
└───────┘    └──────────────────┘
```

### Labels on a cycle of two states

When two states point at each other, both lines and both labels share the narrow gap between them.
A label can cover one of the lines.

```mermaid
stateDiagram-v2
  Idle --> Running : start
  Running --> Idle : stop
```

```text
┌──────┐
│ Idle │
└──┬───┘
   │  ▴
start │
   ▾ stop
 ┌────┴────┐
 │ Running │
 └─────────┘
```

### Messages to oneself are small

A message from a participant to itself is a loop two columns wide under its label, easy to miss in a busy diagram.

```mermaid
sequenceDiagram
  Alice->>Alice: think
  Alice->>Bob: hi
  Bob-->>Bob: ponder over it
```

```text
┌───────┐   ┌─────┐
│ Alice │   │ Bob │
└───┬───┘   └──┬──┘
    │          │
    │ think    │
    │──┐       │
    │◂─┘       │
    │          │
    │    hi    │
    │─────────▸│
    │          │
    │          │ ponder over it
    │          │╌╌┐
    │          │◂╌┘
    │          │
┌───┴───┐   ┌──┴──┐
│ Alice │   │ Bob │
└───────┘   └─────┘
```

## Details per kind

At 80 columns; the [scoreboard's metrics](../scoreboard/README.md#metrics) define every column.
Median and p95 are wall times as above.
Each kind's summary adds 100 columns, layout counts on the inputs every tool drew, and vt-mermaid's exact geometry.

### Flowchart

946 inputs, 925 with a meaning from mermaid; [full summary](../scoreboard/results/summary.md).

| Tool | Rendered | Refused | Crashed | Timed out | Fits | Node labels | Edge labels | Arrows right | Score | Median ms | p95 ms |
|---|--:|--:|--:|--:|--:|--:|--:|--:|--:|--:|--:|
| vt-mermaid 0.6.1 | 898 | 48 | 0 | 0 | 898 | 97.2% | 94.6% | 89.5% | 95.6 | 7 | 11 |
| mermaid-text 0.58.0 | 777 | 159 | 0 | 10 | 771 | 81.6% | 80.7% | 78.4% | 80.9 | 7 | 11 |
| mermaid-ascii 1.6.2 | 751 | 143 | 45 | 7 | 595 | 79.1% | 78.5% | 74.2% | 75.1 | 15 | 31 |
| beautiful-mermaid 1.1.3 | 715 | 216 | 3 | 12 | 655 | 55.8% | 62.5% | 47.2% | 60.7 | 101 | 191 |
| termaid 0.14.1 | 920 | 20 | 0 | 6 | 867 | 97.4% | 97.3% | 89.6% | 94.7 | 71 | 137 |

### Sequence

394 inputs, 386 with a meaning from mermaid; [full summary](../scoreboard/results/sequence/summary.md).

| Tool | Rendered | Refused | Crashed | Timed out | Fits | Node labels | Edge labels | Arrows right | Score | Median ms | p95 ms |
|---|--:|--:|--:|--:|--:|--:|--:|--:|--:|--:|--:|
| vt-mermaid 0.6.1 | 386 | 8 | 0 | 0 | 386 | 97.3% | 98.3% | 100.0% | 99.0 | 8 | 16 |
| mermaid-text 0.58.0 | 164 | 230 | 0 | 0 | 164 | 41.2% | 40.9% | 38.9% | 40.8 | 8 | 13 |
| mermaid-ascii 1.6.2 | 211 | 183 | 0 | 0 | 179 | 54.4% | 55.8% | 46.9% | 52.3 | 17 | 31 |
| beautiful-mermaid 1.1.3 | 301 | 93 | 0 | 0 | 230 | 69.1% | 68.3% | 44.0% | 65.3 | 172 | 266 |
| termaid 0.14.1 | 371 | 23 | 0 | 0 | 370 | 83.2% | 79.1% | 77.2% | 85.7 | 129 | 203 |

### State

279 inputs, 276 with a meaning from mermaid; [full summary](../scoreboard/results/state/summary.md).

| Tool | Rendered | Refused | Crashed | Timed out | Fits | Node labels | Edge labels | Arrows right | Score | Median ms | p95 ms |
|---|--:|--:|--:|--:|--:|--:|--:|--:|--:|--:|--:|
| vt-mermaid 0.6.1 | 269 | 10 | 0 | 0 | 269 | 100.0% | 95.5% | 94.2% | 99.2 | 8 | 13 |
| mermaid-text 0.58.0 | 177 | 102 | 0 | 0 | 177 | 63.5% | 46.4% | 56.5% | 62.3 | 8 | 14 |
| mermaid-ascii 1.6.2 | 0 | 279 | 0 | 0 | 0 | 0.0% | 0.0% | 0.0% | 0.0 | 16 | 30 |
| beautiful-mermaid 1.1.3 | 247 | 32 | 0 | 0 | 217 | 81.4% | 78.2% | 51.8% | 79.7 | 172 | 227 |
| termaid 0.14.1 | 248 | 31 | 0 | 0 | 216 | 82.0% | 95.9% | 79.7% | 83.1 | 117 | 159 |

### Class

372 inputs, 315 with a meaning from mermaid; [full summary](../scoreboard/results/class/summary.md).

| Tool | Rendered | Refused | Crashed | Timed out | Fits | Node labels | Edge labels | Arrows right | Score | Median ms | p95 ms |
|---|--:|--:|--:|--:|--:|--:|--:|--:|--:|--:|--:|
| vt-mermaid 0.6.1 | 313 | 59 | 0 | 0 | 313 | 98.6% | 100.0% | 98.7% | 98.6 | 8 | 11 |
| mermaid-text 0.58.0 | 69 | 303 | 0 | 0 | 69 | 21.7% | 2.8% | 21.6% | 21.2 | 8 | 10 |
| mermaid-ascii 1.6.2 | 0 | 372 | 0 | 0 | 0 | 0.0% | 0.0% | 0.0% | 0.0 | 16 | 24 |
| beautiful-mermaid 1.1.3 | 325 | 47 | 0 | 0 | 255 | 73.2% | 43.9% | 70.5% | 74.9 | 155 | 186 |
| termaid 0.14.1 | 345 | 27 | 0 | 0 | 273 | 81.8% | 97.0% | 80.0% | 83.9 | 116 | 140 |

### ER

315 inputs, 312 with a meaning from mermaid; [full summary](../scoreboard/results/er/summary.md).

| Tool | Rendered | Refused | Crashed | Timed out | Fits | Node labels | Edge labels | Arrows right | Score | Median ms | p95 ms |
|---|--:|--:|--:|--:|--:|--:|--:|--:|--:|--:|--:|
| vt-mermaid 0.6.1 | 312 | 3 | 0 | 0 | 312 | 100.0% | 99.6% | 100.0% | 99.6 | 8 | 12 |
| mermaid-text 0.58.0 | 155 | 160 | 0 | 0 | 155 | 45.5% | 49.8% | 49.7% | 47.7 | 8 | 11 |
| mermaid-ascii 1.6.2 | 268 | 47 | 0 | 0 | 220 | 85.8% | 86.9% | 85.3% | 80.5 | 16 | 25 |
| beautiful-mermaid 1.1.3 | 249 | 66 | 0 | 0 | 249 | 69.9% | 62.9% | 79.8% | 73.2 | 154 | 188 |
| termaid 0.14.1 | 283 | 32 | 0 | 0 | 258 | 86.5% | 85.3% | 90.7% | 85.5 | 113 | 139 |

### Block

121 inputs, 121 with a meaning from mermaid; [full summary](../scoreboard/results/block/summary.md).

| Tool | Rendered | Refused | Crashed | Timed out | Fits | Node labels | Edge labels | Arrows right | Score | Median ms | p95 ms |
|---|--:|--:|--:|--:|--:|--:|--:|--:|--:|--:|--:|
| vt-mermaid 0.6.1 | 121 | 0 | 0 | 0 | 121 | 99.7% | 100.0% | 100.0% | 99.6 | 8 | 10 |
| mermaid-text 0.58.0 | 117 | 4 | 0 | 0 | 117 | 89.8% | 100.0% | 95.9% | 93.2 | 8 | 11 |
| mermaid-ascii 1.6.2 | 0 | 121 | 0 | 0 | 0 | 0.0% | 0.0% | 0.0% | 0.0 | 15 | 21 |
| beautiful-mermaid 1.1.3 | 0 | 121 | 0 | 0 | 0 | 0.0% | 0.0% | 0.0% | 0.0 | 149 | 176 |
| termaid 0.14.1 | 121 | 0 | 0 | 0 | 112 | 98.8% | 66.7% | 96.7% | 97.0 | 109 | 125 |

### Architecture

58 inputs, 50 with a meaning from mermaid; [full summary](../scoreboard/results/architecture/summary.md).

| Tool | Rendered | Refused | Crashed | Timed out | Fits | Node labels | Edge labels | Arrows right | Score | Median ms | p95 ms |
|---|--:|--:|--:|--:|--:|--:|--:|--:|--:|--:|--:|
| vt-mermaid 0.6.1 | 48 | 10 | 0 | 0 | 48 | 100.0% | 100.0% | 96.0% | 97.0 | 8 | 15 |
| mermaid-text 0.58.0 | 23 | 35 | 0 | 0 | 23 | 56.4% | 0.0% | 30.0% | 52.5 | 8 | 11 |
| mermaid-ascii 1.6.2 | 0 | 58 | 0 | 0 | 0 | 0.0% | 0.0% | 0.0% | 0.0 | 16 | 21 |
| beautiful-mermaid 1.1.3 | 0 | 58 | 0 | 0 | 0 | 0.0% | 0.0% | 0.0% | 0.0 | 145 | 178 |
| termaid 0.14.1 | 44 | 14 | 0 | 0 | 40 | 91.5% | 0.0% | 58.0% | 82.8 | 108 | 142 |

### Requirement

186 inputs, 186 with a meaning from mermaid; [full summary](../scoreboard/results/requirement/summary.md).

| Tool | Rendered | Refused | Crashed | Timed out | Fits | Node labels | Edge labels | Arrows right | Score | Median ms | p95 ms |
|---|--:|--:|--:|--:|--:|--:|--:|--:|--:|--:|--:|
| vt-mermaid 0.6.1 | 186 | 0 | 0 | 0 | 186 | 99.2% | 100.0% | 100.0% | 99.6 | 8 | 11 |
| mermaid-text 0.58.0 | 147 | 39 | 0 | 0 | 147 | 77.5% | 87.8% | 9.7% | 68.0 | 8 | 10 |
| mermaid-ascii 1.6.2 | 0 | 186 | 0 | 0 | 0 | 0.0% | 0.0% | 0.0% | 0.0 | 16 | 21 |
| beautiful-mermaid 1.1.3 | 0 | 186 | 0 | 0 | 0 | 0.0% | 0.0% | 0.0% | 0.0 | 148 | 178 |
| termaid 0.14.1 | 0 | 186 | 0 | 0 | 0 | 0.0% | 0.0% | 0.0% | 0.0 | 100 | 114 |

### Timeline

55 inputs, 55 with a meaning from mermaid; [full summary](../scoreboard/results/timeline/summary.md).

| Tool | Rendered | Refused | Crashed | Timed out | Fits | Node labels | Edge labels | Arrows right | Score | Median ms | p95 ms |
|---|--:|--:|--:|--:|--:|--:|--:|--:|--:|--:|--:|
| vt-mermaid 0.6.1 | 55 | 0 | 0 | 0 | 55 | 100.0% | 100.0% | 100.0% | 100.0 | 7 | 10 |
| mermaid-text 0.58.0 | 49 | 6 | 0 | 0 | 49 | 86.7% | 71.4% | 89.1% | 82.9 | 7 | 9 |
| mermaid-ascii 1.6.2 | 0 | 55 | 0 | 0 | 0 | 0.0% | 0.0% | 0.0% | 0.0 | 15 | 21 |
| beautiful-mermaid 1.1.3 | 0 | 55 | 0 | 0 | 0 | 0.0% | 0.0% | 0.0% | 0.0 | 144 | 166 |
| termaid 0.14.1 | 55 | 0 | 0 | 0 | 53 | 100.0% | 93.3% | 100.0% | 98.0 | 106 | 117 |

### Git graph

258 inputs, 234 with a meaning from mermaid; [full summary](../scoreboard/results/git/summary.md).

| Tool | Rendered | Refused | Crashed | Timed out | Fits | Node labels | Edge labels | Arrows right | Score | Median ms | p95 ms |
|---|--:|--:|--:|--:|--:|--:|--:|--:|--:|--:|--:|
| vt-mermaid 0.6.1 | 234 | 24 | 0 | 0 | 234 | 100.0% | – | 100.0% | 99.1 | 8 | 10 |
| mermaid-text 0.58.0 | 141 | 117 | 0 | 0 | 141 | 56.1% | – | 56.8% | 56.4 | 8 | 10 |
| mermaid-ascii 1.6.2 | 0 | 258 | 0 | 0 | 0 | 0.0% | – | 0.0% | 0.0 | 15 | 23 |
| beautiful-mermaid 1.1.3 | 0 | 258 | 0 | 0 | 0 | 0.0% | – | 0.0% | 0.0 | 147 | 168 |
| termaid 0.14.1 | 247 | 11 | 0 | 0 | 210 | 96.5% | – | 97.9% | 87.1 | 108 | 125 |

### Gantt

75 inputs, 75 with a meaning from mermaid; [full summary](../scoreboard/results/gantt/summary.md).

| Tool | Rendered | Refused | Crashed | Timed out | Fits | Node labels | Edge labels | Arrows right | Score | Median ms | p95 ms |
|---|--:|--:|--:|--:|--:|--:|--:|--:|--:|--:|--:|
| vt-mermaid 0.6.1 | 69 | 6 | 0 | 0 | 69 | 94.9% | – | 92.0% | 95.2 | 8 | 12 |
| mermaid-text 0.58.0 | 25 | 50 | 0 | 0 | 25 | 34.6% | – | 33.3% | 35.2 | 8 | 11 |
| mermaid-ascii 1.6.2 | 0 | 75 | 0 | 0 | 0 | 0.0% | – | 0.0% | 0.0 | 17 | 29 |
| beautiful-mermaid 1.1.3 | 0 | 75 | 0 | 0 | 0 | 0.0% | – | 0.0% | 0.0 | 145 | 199 |
| termaid 0.14.1 | 66 | 9 | 0 | 0 | 17 | 98.5% | – | 88.0% | 83.9 | 117 | 174 |

## Tools and machine

| Tool | Version | Runs as |
|---|---|---|
| [vt-mermaid](https://github.com/vmeyet/vt-mermaid) | 0.6.1 | Rust, in-process in a child of the runner |
| [mermaid-text](https://crates.io/crates/mermaid-text) | 0.58.0 | Rust, in-process in a child of the runner |
| [mermaid-ascii](https://github.com/AlexanderGrooff/mermaid-ascii) | 1.6.2 | Go, its release binary with `--max-width` |
| [beautiful-mermaid](https://github.com/lukilabs/beautiful-mermaid) | 1.1.3 | TypeScript, `renderMermaidASCII` in Node |
| [termaid](https://github.com/fasouto/termaid) | 0.14.1 | Python, its command line with `--width` |

- Date: 2026-12-29
- CPU: Apple M5, 10 cores
- OS: macOS 27.0.1
- Rust: rustc 1.100.1 (20ddd0171 2026-11-25)
- Node: v24.15.0
- Python: Python 3.14.8
- Corpus and oracle: mermaid 12.3.0
- Deadline: 10 seconds per input; a tool still running is killed and counts as timed out.

## Reproduce

```sh
scoreboard/install.sh
cargo run --release --example scoreboard -- --markdown docs/comparison.md
```

- Needs Rust (the toolchain in `rust-toolchain.toml`), `curl` and `shasum` for mermaid-ascii, Node.js with npm for beautiful-mermaid, and Python 3 for termaid.
- `install.sh` is the only step that uses the network.
  It installs the pinned versions outside the repository, in `~/.cache/vt-scoreboard`, and checks the sha256 of mermaid-ascii and termaid.
- A tool that is not installed is skipped and keeps its last committed results.
- The run also rewrites `scoreboard/results/`, and took 6 minutes here.
- Scores do not change between runs on the same code, except for a few flowcharts that mermaid-text 0.58.0 draws differently each time; times and the machine do.
