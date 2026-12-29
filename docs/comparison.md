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
| vt-mermaid 0.6.1 | 95.7 | 99.0 | 99.2 | 98.5 | 99.5 | 99.6 | 97.0 | 99.6 | 100.0 | 99.1 | 95.2 |
| mermaid-text 0.58.0 | 77.2 | 40.8 | 61.6 | 21.1 | 46.8 | 93.2 | 52.5 | 68.3 | 82.9 | 56.4 | 35.2 |
| mermaid-ascii 1.6.2 | 75.3 | 52.3 | 0.0 | 0.0 | 79.6 | 0.0 | 0.0 | 0.0 | 0.0 | 0.0 | 0.0 |
| beautiful-mermaid 1.1.3 | 64.3 | 65.3 | 79.4 | 75.2 | 73.4 | 0.0 | 0.0 | 0.0 | 0.0 | 0.0 | 0.0 |
| termaid 0.14.1 | 94.7 | 85.7 | 83.6 | 84.2 | 85.8 | 97.0 | 82.8 | 0.0 | 98.0 | 87.1 | 83.9 |

### 100 columns

| Tool | Flowchart | Sequence | State | Class | ER | Block | Architecture | Requirement | Timeline | Git graph | Gantt |
|---|--:|--:|--:|--:|--:|--:|--:|--:|--:|--:|--:|
| vt-mermaid 0.6.1 | 95.7 | 99.7 | 99.1 | 98.5 | 99.5 | 99.6 | 97.0 | 99.3 | 100.0 | 99.1 | 95.5 |
| mermaid-text 0.58.0 | 82.1 | 44.1 | 66.1 | 22.5 | 45.3 | 93.2 | 54.9 | 68.3 | 82.9 | 56.4 | 41.2 |
| mermaid-ascii 1.6.2 | 76.4 | 52.4 | 0.0 | 0.0 | 81.7 | 0.0 | 0.0 | 0.0 | 0.0 | 0.0 | 0.0 |
| beautiful-mermaid 1.1.3 | 64.6 | 66.0 | 80.2 | 76.2 | 73.4 | 0.0 | 0.0 | 0.0 | 0.0 | 0.0 | 0.0 |
| termaid 0.14.1 | 95.5 | 87.6 | 84.2 | 84.3 | 87.0 | 98.0 | 82.8 | 0.0 | 98.0 | 88.0 | 98.5 |

## It's our own metric: here are its rules

We wrote this score while building vt-mermaid, so it rewards what we chose to care about.
Read it as a ranking aid, not a verdict.
Every tool's text output is read by the same code ([`metrics.rs`](../scoreboard/metrics.rs), [`lines.rs`](../scoreboard/lines.rs)), at 80 and 100 columns.
What a drawing must show comes from what mermaid.js 12.4.1 itself makes of the input ([oracle](../oracle/README.md)).

Each input scores from 0 to 100, rounded to a whole number:

| Part | Points | Read from the text |
|---|---|---|
| Labels | 50 × the share found | Node and edge labels together. A label is found when every word of it appears somewhere in the drawing, markup removed. Full points when mermaid expects no label. |
| Fits | 20 or 0 | The widest row is at most the columns asked for. |
| Arrowheads | 15 × (1 − min(\|drawn − expected\|, e) ÷ e), with e = max(expected, 1) | Arrowhead glyphs, plus one per edge merged into a shared head. Block diagrams leave hollow heads out, as a block arrow draws them on its own sides. Class diagrams count triangles and diamonds too. ER diagrams, timelines, git graphs and gantt charts count none, so every drawing of them gets these 15 points. |
| Crossings | 15 ÷ (1 + crossings) | `┼`-like glyphs, without those where merged edges part or gather. In ER diagrams only a `┼` joined on all four sides, as crow's feet use `┼` as a bar. Timelines and gantt charts count none, for every tool: they have no edges to cross, so a `┼` there is where two of their parts meet. |

- A refusal, a crash or a timeout scores 0.
- The mean is over the inputs where mermaid's meaning has at least one node: 1319 of 1370 flowcharts, 386 of 394 sequence diagrams, 276 of 287 state diagrams, 322 of 381 class diagrams, 318 of 323 ER diagrams, 121 of 121 block diagrams, 39 of 58 architecture diagrams, 189 of 190 requirement diagrams, 55 of 55 timelines, 234 of 258 git graphs, 67 of 75 gantt charts.
- It does not judge how easy a drawing is to follow, nor its size: the per-kind summaries count rows, area and bends on the inputs every tool drew.
- Words can match elsewhere in the drawing, and a label cut short with `⋯` counts as missing.
- Glyph counts are proxies; vt-mermaid's exact geometry, in the same summaries, shows how far off they are.
- mermaid-text, mermaid-ascii and beautiful-mermaid get the source without its front matter (`---` … `---`), which they refuse; termaid gets it whole, as vt-mermaid does.
- The full rules are in the [scoreboard's metrics](../scoreboard/README.md#metrics).

## Agreement with mermaid

vt-mermaid's parsers are mermaid 12.4.1's, rewritten by hand.
Two levels are checked against mermaid.js on the corpus:

- Level A, the verdict: `render` refuses a source as `Invalid` exactly when mermaid refuses it.
  Measured by this run through `render`, at 100 columns.
  An input over a size or count limit (`TooLong`, `TooManyNodes`…) stops being read before its verdict is known, so it is not judged.
- Level B, the meaning: on every input both accept, the same nodes, edges, labels and groups.
  Checked by the crate's tests (`src/<kind>/parse/agreement.rs`), which fail on any difference, not by this run.

| Kind | Inputs | mermaid accepts | Read whole | Level A: same verdict | Level B: inputs compared |
|---|--:|--:|--:|--:|--:|
| Flowchart | 1370 | 1344 | 1357 | 1357 of 1357 | 1344 |
| Sequence | 394 | 386 | 394 | 394 of 394 | 386 |
| State | 287 | 284 | 287 | 287 of 287 | 284 |
| Class | 381 | 324 | 381 | 381 of 381 | 324 |
| ER | 323 | 320 | 323 | 323 of 323 | 320 |
| Block | 121 | 121 | 121 | 121 of 121 | 121 |
| Architecture | 58 | 50 | 58 | 58 of 58 | 50 |
| Requirement | 190 | 189 | 190 | 190 of 190 | 189 |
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
| Flowchart | 1370 | 25 µs | 691 µs | 37.1 ms | drawn 1317, Invalid 25, empty 15, TooLong 8, TooManyNodes 3, TooManyEdges 2 |
| Sequence | 394 | 12 µs | 260 µs | 649 µs | drawn 386, Invalid 8 |
| State | 287 | 30 µs | 175 µs | 3.3 ms | drawn 277, empty 7, Invalid 3 |
| Class | 381 | 15 µs | 243 µs | 556 µs | drawn 322, Invalid 57, empty 2 |
| ER | 323 | 27 µs | 156 µs | 231 µs | drawn 320, Invalid 3 |
| Block | 121 | 8 µs | 23 µs | 102 µs | drawn 121 |
| Architecture | 58 | 13 µs | 232 µs | 2.8 ms | drawn 48, Invalid 8, empty 2 |
| Requirement | 190 | 30 µs | 281 µs | 372 µs | drawn 189, Invalid 1 |
| Timeline | 55 | 15 µs | 35 µs | 84 µs | drawn 55 |
| Git graph | 258 | 7 µs | 20 µs | 29 µs | drawn 234, Invalid 24 |
| Gantt | 75 | 17 µs | 51 µs | 64 µs | drawn 69, Invalid 3, empty 3 |

### Every tool, start-up included

Wall time of one child process per input at 80 columns, as median / p95 / slowest in milliseconds.
The runs share all cores, and start-up counts: Node starts again for every input of beautiful-mermaid, Python for every input of termaid.
Only the order of magnitude means something here.

| Tool | Flowchart | Sequence | State | Class | ER | Block | Architecture | Requirement | Timeline | Git graph | Gantt |
|---|--:|--:|--:|--:|--:|--:|--:|--:|--:|--:|--:|
| vt-mermaid | 7 / 10 / 41 | 7 / 10 / 15 | 7 / 11 / 20 | 7 / 10 / 14 | 7 / 10 / 16 | 6 / 9 / 14 | 6 / 11 / 16 | 7 / 10 / 12 | 6 / 9 / 10 | 6 / 9 / 13 | 6 / 9 / 12 |
| mermaid-text | 6 / 11 / 10449 | 6 / 9 / 14 | 7 / 12 / 20 | 6 / 9 / 14 | 6 / 9 / 12 | 6 / 8 / 12 | 6 / 9 / 10 | 6 / 9 / 14 | 6 / 8 / 13 | 6 / 9 / 13 | 6 / 9 / 10 |
| mermaid-ascii | 14 / 33 / 10309 | 14 / 20 / 33 | 14 / 20 / 35 | 14 / 21 / 30 | 14 / 19 / 28 | 14 / 19 / 31 | 14 / 20 / 28 | 14 / 19 / 37 | 14 / 17 / 21 | 14 / 21 / 40 | 14 / 20 / 23 |
| beautiful-mermaid | 103 / 157 / 10172 | 131 / 156 / 203 | 139 / 181 / 296 | 128 / 150 / 178 | 128 / 154 / 196 | 125 / 148 / 170 | 122 / 148 / 151 | 125 / 144 / 161 | 121 / 154 / 186 | 125 / 152 / 198 | 125 / 142 / 170 |
| termaid | 71 / 117 / 10009 | 97 / 128 / 189 | 92 / 117 / 277 | 93 / 110 / 148 | 92 / 108 / 166 | 90 / 105 / 125 | 89 / 106 / 139 | 83 / 94 / 101 | 87 / 99 / 109 | 91 / 104 / 132 | 99 / 114 / 136 |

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
    │─────────────────────────►│
    │                          │
    │          Great!          │
    │◄╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌│
    │                          │
    │      See you later!      │
    │─────────────────────────►│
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
      ▼
  ┌───────┐
  │ Still │
  └─┬─┬───┘
    │ │ ▲
┌───┘ │ │
│     ▼ │
│ ┌─────┴──┐
│ │ Moving │
│ └───┬────┘
│     │
│     │
│     ▼
│ ┌───────┐
│ │ Crash │
│ └───┬───┘
│     │
└─────┤
      ▼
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
| kanban | 46 | 0 | 0 | 0 | 0 | 46 |
| mindmap | 95 | 0 | 87 | 0 | 0 | 87 |
| packet | 26 | 0 | 25 | 0 | 0 | 25 |
| pie | 66 | 0 | 40 | 0 | 0 | 55 |
| quadrant | 49 | 0 | 49 | 0 | 0 | 49 |
| sankey | 30 | 0 | 30 | 0 | 0 | 0 |
| swimlane | 119 | 0 | 0 | 0 | 0 | 3 |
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
   │  ▲
start │
   ▼ stop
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
    │◄─┘       │
    │          │
    │    hi    │
    │─────────►│
    │          │
    │          │ ponder over it
    │          │╌╌┐
    │          │◄╌┘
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

1370 inputs, 1344 with a meaning from mermaid; [full summary](../scoreboard/results/summary.md).

| Tool | Rendered | Refused | Crashed | Timed out | Fits | Node labels | Edge labels | Arrows right | Score | Median ms | p95 ms |
|---|--:|--:|--:|--:|--:|--:|--:|--:|--:|--:|--:|
| vt-mermaid 0.6.1 | 1317 | 53 | 0 | 0 | 1317 | 97.5% | 95.1% | 89.1% | 95.7 | 7 | 10 |
| mermaid-text 0.58.0 | 1088 | 272 | 0 | 10 | 1078 | 78.0% | 81.1% | 75.3% | 77.2 | 6 | 11 |
| mermaid-ascii 1.6.2 | 1121 | 150 | 92 | 7 | 847 | 79.5% | 82.6% | 76.1% | 75.3 | 14 | 33 |
| beautiful-mermaid 1.1.3 | 1089 | 264 | 4 | 13 | 992 | 60.4% | 69.2% | 50.5% | 64.3 | 103 | 157 |
| termaid 0.14.1 | 1344 | 20 | 0 | 6 | 1257 | 97.9% | 98.1% | 88.2% | 94.7 | 71 | 117 |

### Sequence

394 inputs, 386 with a meaning from mermaid; [full summary](../scoreboard/results/sequence/summary.md).

| Tool | Rendered | Refused | Crashed | Timed out | Fits | Node labels | Edge labels | Arrows right | Score | Median ms | p95 ms |
|---|--:|--:|--:|--:|--:|--:|--:|--:|--:|--:|--:|
| vt-mermaid 0.6.1 | 386 | 8 | 0 | 0 | 386 | 97.3% | 98.3% | 100.0% | 99.0 | 7 | 10 |
| mermaid-text 0.58.0 | 164 | 230 | 0 | 0 | 164 | 41.2% | 40.9% | 38.9% | 40.8 | 6 | 9 |
| mermaid-ascii 1.6.2 | 211 | 183 | 0 | 0 | 179 | 54.4% | 55.8% | 46.9% | 52.3 | 14 | 20 |
| beautiful-mermaid 1.1.3 | 301 | 93 | 0 | 0 | 230 | 69.1% | 68.3% | 44.0% | 65.3 | 131 | 156 |
| termaid 0.14.1 | 371 | 23 | 0 | 0 | 370 | 83.2% | 79.1% | 77.2% | 85.7 | 97 | 128 |

### State

287 inputs, 284 with a meaning from mermaid; [full summary](../scoreboard/results/state/summary.md).

| Tool | Rendered | Refused | Crashed | Timed out | Fits | Node labels | Edge labels | Arrows right | Score | Median ms | p95 ms |
|---|--:|--:|--:|--:|--:|--:|--:|--:|--:|--:|--:|
| vt-mermaid 0.6.1 | 277 | 10 | 0 | 0 | 277 | 100.0% | 95.7% | 94.0% | 99.2 | 7 | 11 |
| mermaid-text 0.58.0 | 180 | 107 | 0 | 0 | 180 | 62.7% | 47.2% | 56.0% | 61.6 | 7 | 12 |
| mermaid-ascii 1.6.2 | 0 | 287 | 0 | 0 | 0 | 0.0% | 0.0% | 0.0% | 0.0 | 14 | 20 |
| beautiful-mermaid 1.1.3 | 253 | 34 | 0 | 0 | 223 | 81.0% | 78.7% | 52.1% | 79.4 | 139 | 181 |
| termaid 0.14.1 | 256 | 31 | 0 | 0 | 224 | 82.6% | 96.1% | 80.3% | 83.6 | 92 | 117 |

### Class

381 inputs, 324 with a meaning from mermaid; [full summary](../scoreboard/results/class/summary.md).

| Tool | Rendered | Refused | Crashed | Timed out | Fits | Node labels | Edge labels | Arrows right | Score | Median ms | p95 ms |
|---|--:|--:|--:|--:|--:|--:|--:|--:|--:|--:|--:|
| vt-mermaid 0.6.1 | 322 | 59 | 0 | 0 | 322 | 98.6% | 99.6% | 97.8% | 98.5 | 7 | 10 |
| mermaid-text 0.58.0 | 71 | 310 | 0 | 0 | 71 | 21.6% | 4.3% | 21.0% | 21.1 | 6 | 9 |
| mermaid-ascii 1.6.2 | 0 | 381 | 0 | 0 | 0 | 0.0% | 0.0% | 0.0% | 0.0 | 14 | 21 |
| beautiful-mermaid 1.1.3 | 334 | 47 | 0 | 0 | 262 | 73.8% | 43.7% | 69.4% | 75.2 | 128 | 150 |
| termaid 0.14.1 | 354 | 27 | 0 | 0 | 282 | 82.3% | 97.1% | 79.6% | 84.2 | 93 | 110 |

### ER

323 inputs, 320 with a meaning from mermaid; [full summary](../scoreboard/results/er/summary.md).

| Tool | Rendered | Refused | Crashed | Timed out | Fits | Node labels | Edge labels | Arrows right | Score | Median ms | p95 ms |
|---|--:|--:|--:|--:|--:|--:|--:|--:|--:|--:|--:|
| vt-mermaid 0.6.1 | 320 | 3 | 0 | 0 | 320 | 100.0% | 99.2% | 100.0% | 99.5 | 7 | 10 |
| mermaid-text 0.58.0 | 156 | 167 | 0 | 0 | 156 | 44.7% | 48.8% | 48.8% | 46.8 | 6 | 9 |
| mermaid-ascii 1.6.2 | 272 | 51 | 0 | 0 | 223 | 84.9% | 86.1% | 84.4% | 79.6 | 14 | 19 |
| beautiful-mermaid 1.1.3 | 256 | 67 | 0 | 0 | 256 | 70.0% | 63.5% | 80.0% | 73.4 | 128 | 154 |
| termaid 0.14.1 | 291 | 32 | 0 | 0 | 265 | 86.8% | 85.6% | 90.9% | 85.8 | 92 | 108 |

### Block

121 inputs, 121 with a meaning from mermaid; [full summary](../scoreboard/results/block/summary.md).

| Tool | Rendered | Refused | Crashed | Timed out | Fits | Node labels | Edge labels | Arrows right | Score | Median ms | p95 ms |
|---|--:|--:|--:|--:|--:|--:|--:|--:|--:|--:|--:|
| vt-mermaid 0.6.1 | 121 | 0 | 0 | 0 | 121 | 99.7% | 100.0% | 100.0% | 99.6 | 6 | 9 |
| mermaid-text 0.58.0 | 117 | 4 | 0 | 0 | 117 | 89.8% | 100.0% | 95.9% | 93.2 | 6 | 8 |
| mermaid-ascii 1.6.2 | 0 | 121 | 0 | 0 | 0 | 0.0% | 0.0% | 0.0% | 0.0 | 14 | 19 |
| beautiful-mermaid 1.1.3 | 0 | 121 | 0 | 0 | 0 | 0.0% | 0.0% | 0.0% | 0.0 | 125 | 148 |
| termaid 0.14.1 | 121 | 0 | 0 | 0 | 112 | 98.8% | 66.7% | 96.7% | 97.0 | 90 | 105 |

### Architecture

58 inputs, 50 with a meaning from mermaid; [full summary](../scoreboard/results/architecture/summary.md).

| Tool | Rendered | Refused | Crashed | Timed out | Fits | Node labels | Edge labels | Arrows right | Score | Median ms | p95 ms |
|---|--:|--:|--:|--:|--:|--:|--:|--:|--:|--:|--:|
| vt-mermaid 0.6.1 | 48 | 10 | 0 | 0 | 48 | 100.0% | 100.0% | 96.0% | 97.0 | 6 | 11 |
| mermaid-text 0.58.0 | 23 | 35 | 0 | 0 | 23 | 56.4% | 0.0% | 30.0% | 52.5 | 6 | 9 |
| mermaid-ascii 1.6.2 | 0 | 58 | 0 | 0 | 0 | 0.0% | 0.0% | 0.0% | 0.0 | 14 | 20 |
| beautiful-mermaid 1.1.3 | 0 | 58 | 0 | 0 | 0 | 0.0% | 0.0% | 0.0% | 0.0 | 122 | 148 |
| termaid 0.14.1 | 44 | 14 | 0 | 0 | 40 | 91.5% | 0.0% | 58.0% | 82.8 | 89 | 106 |

### Requirement

190 inputs, 189 with a meaning from mermaid; [full summary](../scoreboard/results/requirement/summary.md).

| Tool | Rendered | Refused | Crashed | Timed out | Fits | Node labels | Edge labels | Arrows right | Score | Median ms | p95 ms |
|---|--:|--:|--:|--:|--:|--:|--:|--:|--:|--:|--:|
| vt-mermaid 0.6.1 | 189 | 1 | 0 | 0 | 189 | 99.2% | 100.0% | 100.0% | 99.6 | 7 | 10 |
| mermaid-text 0.58.0 | 150 | 40 | 0 | 0 | 150 | 77.8% | 88.0% | 9.5% | 68.3 | 6 | 9 |
| mermaid-ascii 1.6.2 | 0 | 190 | 0 | 0 | 0 | 0.0% | 0.0% | 0.0% | 0.0 | 14 | 19 |
| beautiful-mermaid 1.1.3 | 0 | 190 | 0 | 0 | 0 | 0.0% | 0.0% | 0.0% | 0.0 | 125 | 144 |
| termaid 0.14.1 | 0 | 190 | 0 | 0 | 0 | 0.0% | 0.0% | 0.0% | 0.0 | 83 | 94 |

### Timeline

55 inputs, 55 with a meaning from mermaid; [full summary](../scoreboard/results/timeline/summary.md).

| Tool | Rendered | Refused | Crashed | Timed out | Fits | Node labels | Edge labels | Arrows right | Score | Median ms | p95 ms |
|---|--:|--:|--:|--:|--:|--:|--:|--:|--:|--:|--:|
| vt-mermaid 0.6.1 | 55 | 0 | 0 | 0 | 55 | 100.0% | 100.0% | 100.0% | 100.0 | 6 | 9 |
| mermaid-text 0.58.0 | 49 | 6 | 0 | 0 | 49 | 86.7% | 71.4% | 89.1% | 82.9 | 6 | 8 |
| mermaid-ascii 1.6.2 | 0 | 55 | 0 | 0 | 0 | 0.0% | 0.0% | 0.0% | 0.0 | 14 | 17 |
| beautiful-mermaid 1.1.3 | 0 | 55 | 0 | 0 | 0 | 0.0% | 0.0% | 0.0% | 0.0 | 121 | 154 |
| termaid 0.14.1 | 55 | 0 | 0 | 0 | 53 | 100.0% | 93.3% | 100.0% | 98.0 | 87 | 99 |

### Git graph

258 inputs, 234 with a meaning from mermaid; [full summary](../scoreboard/results/git/summary.md).

| Tool | Rendered | Refused | Crashed | Timed out | Fits | Node labels | Edge labels | Arrows right | Score | Median ms | p95 ms |
|---|--:|--:|--:|--:|--:|--:|--:|--:|--:|--:|--:|
| vt-mermaid 0.6.1 | 234 | 24 | 0 | 0 | 234 | 100.0% | – | 100.0% | 99.1 | 6 | 9 |
| mermaid-text 0.58.0 | 141 | 117 | 0 | 0 | 141 | 56.1% | – | 56.8% | 56.4 | 6 | 9 |
| mermaid-ascii 1.6.2 | 0 | 258 | 0 | 0 | 0 | 0.0% | – | 0.0% | 0.0 | 14 | 21 |
| beautiful-mermaid 1.1.3 | 0 | 258 | 0 | 0 | 0 | 0.0% | – | 0.0% | 0.0 | 125 | 152 |
| termaid 0.14.1 | 247 | 11 | 0 | 0 | 210 | 96.5% | – | 97.9% | 87.1 | 91 | 104 |

### Gantt

75 inputs, 75 with a meaning from mermaid; [full summary](../scoreboard/results/gantt/summary.md).

| Tool | Rendered | Refused | Crashed | Timed out | Fits | Node labels | Edge labels | Arrows right | Score | Median ms | p95 ms |
|---|--:|--:|--:|--:|--:|--:|--:|--:|--:|--:|--:|
| vt-mermaid 0.6.1 | 69 | 6 | 0 | 0 | 69 | 94.9% | – | 92.0% | 95.2 | 6 | 9 |
| mermaid-text 0.58.0 | 25 | 50 | 0 | 0 | 25 | 34.6% | – | 33.3% | 35.2 | 6 | 9 |
| mermaid-ascii 1.6.2 | 0 | 75 | 0 | 0 | 0 | 0.0% | – | 0.0% | 0.0 | 14 | 20 |
| beautiful-mermaid 1.1.3 | 0 | 75 | 0 | 0 | 0 | 0.0% | – | 0.0% | 0.0 | 125 | 142 |
| termaid 0.14.1 | 66 | 9 | 0 | 0 | 17 | 98.5% | – | 88.0% | 83.9 | 99 | 114 |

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
- Corpus and oracle: mermaid 12.4.1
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
