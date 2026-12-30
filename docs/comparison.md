# How vt-mermaid compares

vt-mermaid and five other tools that draw Mermaid as text, mermaid 13's own output among them, run on every flowchart, every sequence, state, class, ER, block, architecture and requirement diagram, every mindmap, every user journey, every timeline, every git graph, every gantt chart and every pie chart in mermaid's own test [corpus](../corpus/README.md).
This page is written by the [scoreboard](../scoreboard/README.md) from one run: do not edit it by hand.
The run was on 2026-12-30, took 9 minutes, on Apple M5 (10 cores) with macOS 27.0.1.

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

Mean score out of 100 per diagram kind, higher is better; the best of each kind is in bold.
The [rules](#its-our-own-metric-here-are-its-rules) say what it counts; a refusal scores 0.

### 80 columns

| Kind | vt-mermaid 0.6.1 | mermaid 13.0.0 | termaid 0.14.1 | mermaid-text 0.58.0 | beautiful-mermaid 1.1.3 | mermaid-ascii 1.6.2 |
|---|--:|--:|--:|--:|--:|--:|
| Flowchart | **95.7** | 94.4 | 94.5 | 77.6 | 65.0 | 75.1 |
| Sequence | **99.0** | 93.5 | 86.0 | 40.9 | 65.3 | 52.7 |
| State | **99.2** | 98.0 | 83.6 | 61.6 | 79.4 | 0.0 |
| Class | **98.5** | 96.1 | 84.2 | 21.1 | 75.2 | 0.0 |
| ER | **99.6** | 98.3 | 86.0 | 46.8 | 73.4 | 79.6 |
| Block | **99.6** | 97.2 | 97.0 | 93.2 | 0.0 | 0.0 |
| Architecture | **97.0** | 94.9 | 82.8 | 52.5 | 0.0 | 0.0 |
| Requirement | **99.6** | 96.0 | 0.0 | 68.3 | 0.0 | 0.0 |
| Mindmap | **100.0** | 99.4 | 87.5 | 89.5 | 0.0 | 0.0 |
| Journey | **100.0** | 97.1 | 86.0 | 52.4 | 0.0 | 0.0 |
| Timeline | **100.0** | 99.3 | 98.0 | 82.9 | 0.0 | 0.0 |
| Git graph | **99.1** | 95.2 | 87.1 | 56.4 | 0.0 | 0.0 |
| Gantt | **100.0** | **100.0** | 83.9 | 35.2 | 0.0 | 0.0 |
| Pie | **100.0** | **100.0** | 99.5 | 75.5 | 0.0 | 0.0 |

### 100 columns

| Kind | vt-mermaid 0.6.1 | mermaid 13.0.0 | termaid 0.14.1 | mermaid-text 0.58.0 | beautiful-mermaid 1.1.3 | mermaid-ascii 1.6.2 |
|---|--:|--:|--:|--:|--:|--:|
| Flowchart | **95.7** | 94.8 | 95.4 | 82.0 | 65.4 | 76.2 |
| Sequence | **99.7** | 95.7 | 87.8 | 44.2 | 66.0 | 52.8 |
| State | **99.1** | 98.1 | 84.2 | 66.1 | 80.2 | 0.0 |
| Class | **98.5** | 96.7 | 84.3 | 22.5 | 76.2 | 0.0 |
| ER | **99.6** | 98.3 | 87.3 | 45.3 | 73.4 | 81.7 |
| Block | **99.6** | 98.4 | 98.0 | 93.2 | 0.0 | 0.0 |
| Architecture | **97.0** | 94.9 | 82.8 | 54.9 | 0.0 | 0.0 |
| Requirement | **99.3** | 97.3 | 0.0 | 68.3 | 0.0 | 0.0 |
| Mindmap | **100.0** | 99.4 | 88.8 | 89.8 | 0.0 | 0.0 |
| Journey | **100.0** | 98.1 | 90.8 | 52.4 | 0.0 | 0.0 |
| Timeline | **100.0** | 99.3 | 98.0 | 82.9 | 0.0 | 0.0 |
| Git graph | **99.1** | 95.2 | 88.0 | 56.4 | 0.0 | 0.0 |
| Gantt | **100.0** | **100.0** | 98.5 | 41.2 | 0.0 | 0.0 |
| Pie | **100.0** | **100.0** | 99.5 | 75.5 | 0.0 | 0.0 |

## It's our own metric: here are its rules

We wrote this score while building vt-mermaid, so it rewards what we chose to care about.
Read it as a ranking aid, not a verdict.
Every tool's text output is read by the same code ([`metrics.rs`](../scoreboard/metrics.rs), [`lines.rs`](../scoreboard/lines.rs)), at 80 and 100 columns.
What a drawing must show comes from what mermaid.js 12.4.1 itself makes of the input ([oracle](../oracle/README.md)).

Each input scores from 0 to 100, rounded to a whole number:

| Part | Points | Read from the text |
|---|---|---|
| Labels | 50 × the share found | Node and edge labels together. A label is found when every word of it appears somewhere in the drawing, whole or wrapped after a hyphen, markup removed. Full points when mermaid expects no label. |
| Fits | 20 or 0 | The widest row is at most the columns asked for. |
| Arrowheads | 15 × (1 − min(\|drawn − expected\|, e) ÷ e), with e = max(expected, 1) | Arrowhead glyphs, plus one per edge merged into a shared head or counted on its line (`×4`), without those of a key. Block diagrams leave out the heads a block arrow draws on its own sides. Sequence diagrams count half heads and the `)` of an async message too, and no shared head, as each message has its own. Class diagrams count triangles and diamonds too. ER diagrams, mindmaps, user journeys, timelines, git graphs, gantt charts and pie charts count none, so every drawing of them gets these 15 points. |
| Crossings | 15 ÷ (1 + crossings) | `┼`-like glyphs, without those where merged edges part or gather. In ER diagrams only a `┼` joined on all four sides, as crow's feet use `┼` as a bar. Sequence diagrams, mindmaps, user journeys, timelines, gantt charts and pie charts count none, for every tool: no two of their edges can cross, so a `┼` there is where two of their parts meet, such as a lifeline and a frame. |

- A refusal, a crash or a timeout scores 0.
- The mean is over the inputs where mermaid's meaning has at least one node label: 1298 of 1370 flowcharts, 386 of 394 sequence diagrams, 276 of 287 state diagrams, 322 of 381 class diagrams, 318 of 323 ER diagrams, 121 of 121 block diagrams, 39 of 58 architecture diagrams, 189 of 190 requirement diagrams, 93 of 95 mindmaps, 21 of 24 user journeys, 55 of 55 timelines, 234 of 258 git graphs, 67 of 75 gantt charts, 53 of 66 pie charts.
- It does not judge how easy a drawing is to follow, nor its size: the per-kind summaries count rows, area and bends on the inputs every tool drew.
- Words can match elsewhere in the drawing, and a label cut short with `⋯` counts as missing.
- Glyph counts are proxies; vt-mermaid's exact geometry, in the same summaries, shows how far off they are.
- mermaid-text, mermaid-ascii and beautiful-mermaid get the source without its front matter (`---` … `---`), which they refuse; termaid and mermaid get it whole, as vt-mermaid does.
- The row `mermaid` is the text mermaid 13.0.0 draws, asked for its Unicode glyphs, richer than its ASCII ones.
  Its parsers read some inputs otherwise than mermaid 12.4.1 on purpose; it is still held to what mermaid 12.4.1 reads, as every tool is.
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
| Mindmap | 95 | 93 | 95 | 95 of 95 | 93 |
| Journey | 24 | 24 | 24 | 24 of 24 | 24 |
| Timeline | 55 | 55 | 55 | 55 of 55 | 55 |
| Git graph | 258 | 234 | 258 | 258 of 258 | 234 |
| Gantt | 75 | 75 | 75 | 75 of 75 | 75 |
| Pie | 66 | 63 | 66 | 66 of 66 | 63 |

## Speed

### The library alone

`render` timed in-process at 100 columns, one input at a time; whatever else the machine runs meanwhile slows it down.
An input under 50 ms is timed 5 times and the fastest run kept.
The last column is what `render` returned; the [API docs](https://docs.rs/vt-mermaid/latest/vt_mermaid/enum.Error.html) explain each error.
`empty` is a diagram mermaid accepts but finds nothing to draw in, such as a header alone; the scoreboard counts it as refused.

| Kind | Inputs | Median | p95 | Slowest | Returned |
|---|--:|--:|--:|--:|--:|
| Flowchart | 1370 | 25 µs | 691 µs | 37.2 ms | drawn 1317, Invalid 25, empty 15, TooLong 8, TooManyNodes 3, TooManyEdges 2 |
| Sequence | 394 | 12 µs | 258 µs | 646 µs | drawn 386, Invalid 8 |
| State | 287 | 30 µs | 190 µs | 3.0 ms | drawn 277, empty 7, Invalid 3 |
| Class | 381 | 14 µs | 233 µs | 528 µs | drawn 322, Invalid 57, empty 2 |
| ER | 323 | 24 µs | 147 µs | 224 µs | drawn 320, Invalid 3 |
| Block | 121 | 8 µs | 22 µs | 112 µs | drawn 121 |
| Architecture | 58 | 14 µs | 262 µs | 2.8 ms | drawn 48, Invalid 8, empty 2 |
| Requirement | 190 | 29 µs | 284 µs | 376 µs | drawn 189, Invalid 1 |
| Mindmap | 95 | 3 µs | 42 µs | 43 µs | drawn 93, Invalid 2 |
| Journey | 24 | 50 µs | 99 µs | 118 µs | drawn 24 |
| Timeline | 55 | 15 µs | 35 µs | 86 µs | drawn 55 |
| Git graph | 258 | 8 µs | 21 µs | 30 µs | drawn 234, Invalid 24 |
| Gantt | 75 | 19 µs | 56 µs | 68 µs | drawn 72, empty 3 |
| Pie | 66 | 4 µs | 12 µs | 17 µs | drawn 60, Invalid 3, empty 3 |

### Every tool, start-up included

Wall time of one child process per input at 80 columns, as median / p95 / slowest in milliseconds.
The runs share all cores, and start-up counts: Node starts again for every input of beautiful-mermaid and mermaid, Python for every input of termaid.
Only the order of magnitude means something here.

| Tool | Flowchart | Sequence | State | Class | ER | Block | Architecture | Requirement | Mindmap | Journey | Timeline | Git graph | Gantt | Pie |
|---|--:|--:|--:|--:|--:|--:|--:|--:|--:|--:|--:|--:|--:|--:|
| vt-mermaid | 7 / 11 / 44 | 8 / 10 / 16 | 8 / 11 / 20 | 8 / 11 / 15 | 8 / 10 / 16 | 8 / 10 / 15 | 7 / 11 / 16 | 8 / 10 / 13 | 7 / 10 / 14 | 8 / 9 / 10 | 7 / 10 / 15 | 8 / 10 / 17 | 8 / 12 / 18 | 7 / 11 / 14 |
| mermaid-text | 7 / 12 / 10463 | 7 / 10 / 12 | 8 / 13 / 18 | 7 / 10 / 17 | 7 / 10 / 16 | 7 / 10 / 12 | 6 / 10 / 14 | 7 / 10 / 15 | 7 / 10 / 11 | 8 / 9 / 10 | 7 / 9 / 11 | 7 / 10 / 21 | 8 / 12 / 14 | 7 / 9 / 11 |
| mermaid-ascii | 16 / 38 / 10419 | 15 / 24 / 38 | 15 / 23 / 38 | 15 / 23 / 46 | 15 / 24 / 36 | 14 / 22 / 37 | 14 / 22 / 28 | 15 / 22 / 60 | 15 / 24 / 28 | 16 / 18 / 49 | 14 / 19 / 30 | 15 / 22 / 38 | 15 / 25 / 30 | 14 / 21 / 22 |
| beautiful-mermaid | 132 / 172 / 10191 | 134 / 160 / 213 | 144 / 179 / 200 | 135 / 161 / 214 | 133 / 159 / 247 | 129 / 158 / 186 | 127 / 148 / 167 | 131 / 157 / 207 | 132 / 157 / 190 | 153 / 185 / 206 | 133 / 171 / 195 | 131 / 154 / 188 | 134 / 159 / 189 | 129 / 150 / 159 |
| termaid | 92 / 123 / 10026 | 98 / 126 / 209 | 95 / 118 / 196 | 96 / 120 / 139 | 95 / 112 / 165 | 92 / 110 / 133 | 90 / 127 / 153 | 86 / 101 / 115 | 95 / 128 / 166 | 109 / 122 / 126 | 93 / 112 / 127 | 93 / 111 / 125 | 104 / 122 / 132 | 88 / 103 / 112 |
| mermaid | 225 / 295 / 2351 | 220 / 275 / 336 | 245 / 312 / 412 | 226 / 289 / 326 | 222 / 273 / 322 | 219 / 275 / 322 | 213 / 281 / 320 | 231 / 279 / 318 | 200 / 231 / 246 | 296 / 344 / 384 | 191 / 244 / 316 | 211 / 256 / 292 | 216 / 254 / 322 | 193 / 238 / 255 |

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

**mermaid 13.0.0**

```text
┌───────┐                          ┌──────┐
│ Alice │                          │ John │
└───┬───┘                          └───┬──┘
    ┆                                  ┆
    ┆    Hello John, how are you?      ┆
    ├─────────────────────────────────►┆
    ┆             Great!               ┆
    ┆◄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┤
    ┆         See you later!           ┆
    ├─────────────────────────────────)┆
    ┆                                  ┆
┌───┴───┐                          ┌───┴──┐
│ Alice │                          │ John │
└───────┘                          └──────┘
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
      ●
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

**mermaid 13.0.0**

```text
Simple sample
   ┌─┐
   │●│
   └─┤
     │
     │
    ┌┘
    ▼
┌───────┐
│ Still │
└┬──┬───┘
 │  │ ▲
 │  │ │
┌┘  │ │
│   ▼ │
│ ┌───┴────┐
│ │ Moving │
│ └────┬───┘
│      │
│      │
│      │
│      ▼
│  ┌───────┐
│  │ Crash │
│  └───┬───┘
│      │
│      │
└────┬─┘
     ▼
  ┌───┐
  │ ◎ │
  └───┘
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

**mermaid 13.0.0**

```text
          Order example
        ┌──────────┐
        │ CUSTOMER │
        └────┬─┬───┘
             ╪ V
             ╪ ╪
      ┌──────┘ └┄┄┄┄┄┄┐
      │               ┆
    places           uses
      │               ┆
      o               ╪
      Λ               Λ
  ┌───┴───┐  ┌────────┴─────────┐
  │ ORDER │  │ DELIVERY-ADDRESS │
  └───┬───┘  └──────────────────┘
      ╪
      ╪
      │
   contains
      │
      ╪
      Λ
┌─────┴─────┐
│ LINE-ITEM │
└───────────┘
```


## Kinds other tools draw that we don't yet

vt-mermaid draws 14 kinds; for every other kind mermaid knows, `render` returns `Unsupported`.
Every corpus input of those kinds was run through each tool at 80 columns.
Drawn means the tool exited without error and printed something: the drawing was not checked against mermaid's meaning.

| Kind | Inputs | vt-mermaid | mermaid-text | mermaid-ascii | beautiful-mermaid | termaid | mermaid |
|---|--:|--:|--:|--:|--:|--:|--:|
| agentflow | 296 | 0 | 0 | 0 | 0 | 0 | 283 |
| c4 | 61 | 0 | 0 | 0 | 0 | 0 | 61 |
| cynefin | 32 | 0 | 0 | 0 | 0 | 0 | 32 |
| eventmodeling | 35 | 0 | 0 | 0 | 0 | 0 | 33 |
| info | 8 | 0 | 0 | 0 | 0 | 0 | 6 |
| ishikawa | 18 | 0 | 0 | 0 | 0 | 0 | 18 |
| kanban | 46 | 0 | 0 | 0 | 0 | 46 | 45 |
| packet | 26 | 0 | 25 | 0 | 0 | 25 | 19 |
| quadrant | 49 | 0 | 49 | 0 | 0 | 49 | 48 |
| radar | 36 | 0 | 0 | 0 | 0 | 0 | 20 |
| railroad | 112 | 0 | 0 | 0 | 0 | 0 | 99 |
| sankey | 30 | 0 | 30 | 0 | 0 | 0 | 28 |
| swimlane | 119 | 0 | 0 | 0 | 0 | 3 | 116 |
| tree-view | 65 | 0 | 0 | 0 | 0 | 0 | 65 |
| treemap | 52 | 0 | 0 | 0 | 0 | 43 | 47 |
| unknown | 10 | 0 | 0 | 0 | 0 | 8 | 0 |
| usecase | 206 | 0 | 0 | 0 | 0 | 0 | 130 |
| venn | 48 | 0 | 0 | 0 | 0 | 0 | 45 |
| wardley | 49 | 0 | 0 | 0 | 0 | 0 | 49 |
| xychart | 118 | 0 | 27 | 0 | 68 | 57 | 76 |
| zenuml | 19 | 0 | 0 | 0 | 0 | 0 | 19 |

Among the 14 kinds on the board, mermaid-ascii draws no state diagram and no class diagram and no block diagram and no architecture diagram and no requirement diagram and no mindmap and no user journey and no timeline and no git graph and no gantt chart and no pie chart; beautiful-mermaid draws no block diagram and no architecture diagram and no requirement diagram and no mindmap and no user journey and no timeline and no git graph and no gantt chart and no pie chart; termaid draws no requirement diagram.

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
    └─┬────┘
      │ ▲
start │ │ stop
      ▼ │
  ┌─────┴───┐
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
| vt-mermaid 0.6.1 | 1317 | 53 | 0 | 0 | 1317 | 97.5% | 96.2% | 89.1% | 95.7 | 7 | 11 |
| mermaid-text 0.58.0 | 1088 | 272 | 0 | 10 | 1078 | 78.4% | 81.1% | 75.2% | 77.6 | 7 | 12 |
| mermaid-ascii 1.6.2 | 1121 | 150 | 92 | 7 | 847 | 79.1% | 82.6% | 76.1% | 75.1 | 16 | 38 |
| beautiful-mermaid 1.1.3 | 1088 | 264 | 4 | 14 | 992 | 61.3% | 68.9% | 50.5% | 65.0 | 132 | 172 |
| termaid 0.14.1 | 1342 | 20 | 0 | 8 | 1257 | 97.7% | 97.5% | 88.2% | 94.5 | 92 | 123 |
| mermaid 13.0.0 | 1331 | 39 | 0 | 0 | 1258 | 96.0% | 96.9% | 97.7% | 94.4 | 225 | 295 |

### Sequence

394 inputs, 386 with a meaning from mermaid; [full summary](../scoreboard/results/sequence/summary.md).

| Tool | Rendered | Refused | Crashed | Timed out | Fits | Node labels | Edge labels | Arrows right | Score | Median ms | p95 ms |
|---|--:|--:|--:|--:|--:|--:|--:|--:|--:|--:|--:|
| vt-mermaid 0.6.1 | 386 | 8 | 0 | 0 | 386 | 97.3% | 98.3% | 100.0% | 99.0 | 8 | 10 |
| mermaid-text 0.58.0 | 164 | 230 | 0 | 0 | 164 | 41.2% | 40.9% | 39.6% | 40.9 | 7 | 10 |
| mermaid-ascii 1.6.2 | 211 | 183 | 0 | 0 | 179 | 54.4% | 55.8% | 53.4% | 52.7 | 15 | 24 |
| beautiful-mermaid 1.1.3 | 301 | 93 | 0 | 0 | 230 | 69.1% | 68.3% | 44.0% | 65.3 | 134 | 160 |
| termaid 0.14.1 | 371 | 23 | 0 | 0 | 370 | 83.2% | 79.1% | 81.9% | 86.0 | 98 | 126 |
| mermaid 13.0.0 | 386 | 8 | 0 | 0 | 265 | 99.7% | 99.4% | 100.0% | 93.5 | 220 | 275 |

### State

287 inputs, 284 with a meaning from mermaid; [full summary](../scoreboard/results/state/summary.md).

| Tool | Rendered | Refused | Crashed | Timed out | Fits | Node labels | Edge labels | Arrows right | Score | Median ms | p95 ms |
|---|--:|--:|--:|--:|--:|--:|--:|--:|--:|--:|--:|
| vt-mermaid 0.6.1 | 277 | 10 | 0 | 0 | 277 | 100.0% | 96.6% | 95.4% | 99.2 | 8 | 11 |
| mermaid-text 0.58.0 | 180 | 107 | 0 | 0 | 180 | 62.7% | 47.2% | 56.0% | 61.6 | 8 | 13 |
| mermaid-ascii 1.6.2 | 0 | 287 | 0 | 0 | 0 | 0.0% | 0.0% | 0.0% | 0.0 | 15 | 23 |
| beautiful-mermaid 1.1.3 | 253 | 34 | 0 | 0 | 223 | 81.0% | 78.7% | 52.1% | 79.4 | 144 | 179 |
| termaid 0.14.1 | 256 | 31 | 0 | 0 | 224 | 82.6% | 96.1% | 80.3% | 83.6 | 95 | 118 |
| mermaid 13.0.0 | 277 | 10 | 0 | 0 | 260 | 99.4% | 94.9% | 96.5% | 98.0 | 245 | 312 |

### Class

381 inputs, 324 with a meaning from mermaid; [full summary](../scoreboard/results/class/summary.md).

| Tool | Rendered | Refused | Crashed | Timed out | Fits | Node labels | Edge labels | Arrows right | Score | Median ms | p95 ms |
|---|--:|--:|--:|--:|--:|--:|--:|--:|--:|--:|--:|
| vt-mermaid 0.6.1 | 322 | 59 | 0 | 0 | 322 | 98.6% | 100.0% | 97.8% | 98.5 | 8 | 11 |
| mermaid-text 0.58.0 | 71 | 310 | 0 | 0 | 71 | 21.6% | 4.3% | 21.0% | 21.1 | 7 | 10 |
| mermaid-ascii 1.6.2 | 0 | 381 | 0 | 0 | 0 | 0.0% | 0.0% | 0.0% | 0.0 | 15 | 23 |
| beautiful-mermaid 1.1.3 | 334 | 47 | 0 | 0 | 262 | 73.8% | 43.7% | 69.4% | 75.2 | 135 | 161 |
| termaid 0.14.1 | 354 | 27 | 0 | 0 | 282 | 82.3% | 97.1% | 79.6% | 84.2 | 96 | 120 |
| mermaid 13.0.0 | 322 | 59 | 0 | 0 | 289 | 98.6% | 100.0% | 97.8% | 96.1 | 226 | 289 |

### ER

323 inputs, 320 with a meaning from mermaid; [full summary](../scoreboard/results/er/summary.md).

| Tool | Rendered | Refused | Crashed | Timed out | Fits | Node labels | Edge labels | Arrows right | Score | Median ms | p95 ms |
|---|--:|--:|--:|--:|--:|--:|--:|--:|--:|--:|--:|
| vt-mermaid 0.6.1 | 320 | 3 | 0 | 0 | 320 | 100.0% | 100.0% | 100.0% | 99.6 | 8 | 10 |
| mermaid-text 0.58.0 | 156 | 167 | 0 | 0 | 156 | 44.7% | 48.8% | 48.8% | 46.8 | 7 | 10 |
| mermaid-ascii 1.6.2 | 272 | 51 | 0 | 0 | 223 | 84.9% | 86.1% | 84.4% | 79.6 | 15 | 24 |
| beautiful-mermaid 1.1.3 | 256 | 67 | 0 | 0 | 256 | 70.0% | 63.5% | 80.0% | 73.4 | 133 | 159 |
| termaid 0.14.1 | 291 | 32 | 0 | 0 | 265 | 86.8% | 87.5% | 90.9% | 86.0 | 95 | 112 |
| mermaid 13.0.0 | 320 | 3 | 0 | 0 | 309 | 98.6% | 100.0% | 100.0% | 98.3 | 222 | 273 |

### Block

121 inputs, 121 with a meaning from mermaid; [full summary](../scoreboard/results/block/summary.md).

| Tool | Rendered | Refused | Crashed | Timed out | Fits | Node labels | Edge labels | Arrows right | Score | Median ms | p95 ms |
|---|--:|--:|--:|--:|--:|--:|--:|--:|--:|--:|--:|
| vt-mermaid 0.6.1 | 121 | 0 | 0 | 0 | 121 | 99.7% | 100.0% | 100.0% | 99.6 | 8 | 10 |
| mermaid-text 0.58.0 | 117 | 4 | 0 | 0 | 117 | 89.8% | 100.0% | 95.9% | 93.2 | 7 | 10 |
| mermaid-ascii 1.6.2 | 0 | 121 | 0 | 0 | 0 | 0.0% | 0.0% | 0.0% | 0.0 | 14 | 22 |
| beautiful-mermaid 1.1.3 | 0 | 121 | 0 | 0 | 0 | 0.0% | 0.0% | 0.0% | 0.0 | 129 | 158 |
| termaid 0.14.1 | 121 | 0 | 0 | 0 | 112 | 98.8% | 66.7% | 96.7% | 97.0 | 92 | 110 |
| mermaid 13.0.0 | 121 | 0 | 0 | 0 | 120 | 95.4% | 100.0% | 100.0% | 97.2 | 219 | 275 |

### Architecture

58 inputs, 50 with a meaning from mermaid; [full summary](../scoreboard/results/architecture/summary.md).

| Tool | Rendered | Refused | Crashed | Timed out | Fits | Node labels | Edge labels | Arrows right | Score | Median ms | p95 ms |
|---|--:|--:|--:|--:|--:|--:|--:|--:|--:|--:|--:|
| vt-mermaid 0.6.1 | 48 | 10 | 0 | 0 | 48 | 100.0% | 100.0% | 96.0% | 97.0 | 7 | 11 |
| mermaid-text 0.58.0 | 23 | 35 | 0 | 0 | 23 | 56.4% | 0.0% | 30.0% | 52.5 | 6 | 10 |
| mermaid-ascii 1.6.2 | 0 | 58 | 0 | 0 | 0 | 0.0% | 0.0% | 0.0% | 0.0 | 14 | 22 |
| beautiful-mermaid 1.1.3 | 0 | 58 | 0 | 0 | 0 | 0.0% | 0.0% | 0.0% | 0.0 | 127 | 148 |
| termaid 0.14.1 | 44 | 14 | 0 | 0 | 40 | 91.5% | 0.0% | 58.0% | 82.8 | 90 | 127 |
| mermaid 13.0.0 | 39 | 19 | 0 | 0 | 35 | 100.0% | 100.0% | 78.0% | 94.9 | 213 | 281 |

### Requirement

190 inputs, 189 with a meaning from mermaid; [full summary](../scoreboard/results/requirement/summary.md).

| Tool | Rendered | Refused | Crashed | Timed out | Fits | Node labels | Edge labels | Arrows right | Score | Median ms | p95 ms |
|---|--:|--:|--:|--:|--:|--:|--:|--:|--:|--:|--:|
| vt-mermaid 0.6.1 | 189 | 1 | 0 | 0 | 189 | 99.2% | 100.0% | 100.0% | 99.6 | 8 | 10 |
| mermaid-text 0.58.0 | 150 | 40 | 0 | 0 | 150 | 77.8% | 88.0% | 9.5% | 68.3 | 7 | 10 |
| mermaid-ascii 1.6.2 | 0 | 190 | 0 | 0 | 0 | 0.0% | 0.0% | 0.0% | 0.0 | 15 | 22 |
| beautiful-mermaid 1.1.3 | 0 | 190 | 0 | 0 | 0 | 0.0% | 0.0% | 0.0% | 0.0 | 131 | 157 |
| termaid 0.14.1 | 0 | 190 | 0 | 0 | 0 | 0.0% | 0.0% | 0.0% | 0.0 | 86 | 101 |
| mermaid 13.0.0 | 189 | 1 | 0 | 0 | 162 | 98.0% | 100.0% | 100.0% | 96.0 | 231 | 279 |

### Mindmap

95 inputs, 93 with a meaning from mermaid; [full summary](../scoreboard/results/mindmap/summary.md).

| Tool | Rendered | Refused | Crashed | Timed out | Fits | Node labels | Edge labels | Arrows right | Score | Median ms | p95 ms |
|---|--:|--:|--:|--:|--:|--:|--:|--:|--:|--:|--:|
| vt-mermaid 0.6.1 | 93 | 2 | 0 | 0 | 93 | 99.9% | – | 100.0% | 100.0 | 7 | 10 |
| mermaid-text 0.58.0 | 87 | 8 | 0 | 0 | 87 | 87.6% | – | 91.4% | 89.5 | 7 | 10 |
| mermaid-ascii 1.6.2 | 0 | 95 | 0 | 0 | 0 | 0.0% | – | 0.0% | 0.0 | 15 | 24 |
| beautiful-mermaid 1.1.3 | 0 | 95 | 0 | 0 | 0 | 0.0% | – | 0.0% | 0.0 | 132 | 157 |
| termaid 0.14.1 | 87 | 8 | 0 | 0 | 69 | 91.3% | – | 91.4% | 87.5 | 95 | 128 |
| mermaid 13.0.0 | 93 | 2 | 0 | 0 | 93 | 98.9% | – | 100.0% | 99.4 | 200 | 231 |

### Journey

24 inputs, 24 with a meaning from mermaid; [full summary](../scoreboard/results/journey/summary.md).

| Tool | Rendered | Refused | Crashed | Timed out | Fits | Node labels | Edge labels | Arrows right | Score | Median ms | p95 ms |
|---|--:|--:|--:|--:|--:|--:|--:|--:|--:|--:|--:|
| vt-mermaid 0.6.1 | 24 | 0 | 0 | 0 | 24 | 100.0% | 100.0% | 100.0% | 100.0 | 8 | 9 |
| mermaid-text 0.58.0 | 13 | 11 | 0 | 0 | 13 | 52.4% | 55.0% | 54.2% | 52.4 | 8 | 9 |
| mermaid-ascii 1.6.2 | 0 | 24 | 0 | 0 | 0 | 0.0% | 0.0% | 0.0% | 0.0 | 16 | 18 |
| beautiful-mermaid 1.1.3 | 0 | 24 | 0 | 0 | 0 | 0.0% | 0.0% | 0.0% | 0.0 | 153 | 185 |
| termaid 0.14.1 | 23 | 1 | 0 | 0 | 10 | 100.0% | 90.0% | 95.8% | 86.0 | 109 | 122 |
| mermaid 13.0.0 | 23 | 1 | 0 | 0 | 20 | 100.0% | 100.0% | 95.8% | 97.1 | 296 | 344 |

### Timeline

55 inputs, 55 with a meaning from mermaid; [full summary](../scoreboard/results/timeline/summary.md).

| Tool | Rendered | Refused | Crashed | Timed out | Fits | Node labels | Edge labels | Arrows right | Score | Median ms | p95 ms |
|---|--:|--:|--:|--:|--:|--:|--:|--:|--:|--:|--:|
| vt-mermaid 0.6.1 | 55 | 0 | 0 | 0 | 55 | 100.0% | 100.0% | 100.0% | 100.0 | 7 | 10 |
| mermaid-text 0.58.0 | 49 | 6 | 0 | 0 | 49 | 86.7% | 71.4% | 89.1% | 82.9 | 7 | 9 |
| mermaid-ascii 1.6.2 | 0 | 55 | 0 | 0 | 0 | 0.0% | 0.0% | 0.0% | 0.0 | 14 | 19 |
| beautiful-mermaid 1.1.3 | 0 | 55 | 0 | 0 | 0 | 0.0% | 0.0% | 0.0% | 0.0 | 133 | 171 |
| termaid 0.14.1 | 55 | 0 | 0 | 0 | 53 | 100.0% | 93.3% | 100.0% | 98.0 | 93 | 112 |
| mermaid 13.0.0 | 55 | 0 | 0 | 0 | 53 | 100.0% | 100.0% | 100.0% | 99.3 | 191 | 244 |

### Git graph

258 inputs, 234 with a meaning from mermaid; [full summary](../scoreboard/results/git/summary.md).

| Tool | Rendered | Refused | Crashed | Timed out | Fits | Node labels | Edge labels | Arrows right | Score | Median ms | p95 ms |
|---|--:|--:|--:|--:|--:|--:|--:|--:|--:|--:|--:|
| vt-mermaid 0.6.1 | 234 | 24 | 0 | 0 | 234 | 100.0% | – | 100.0% | 99.1 | 8 | 10 |
| mermaid-text 0.58.0 | 141 | 117 | 0 | 0 | 141 | 56.1% | – | 56.8% | 56.4 | 7 | 10 |
| mermaid-ascii 1.6.2 | 0 | 258 | 0 | 0 | 0 | 0.0% | – | 0.0% | 0.0 | 15 | 22 |
| beautiful-mermaid 1.1.3 | 0 | 258 | 0 | 0 | 0 | 0.0% | – | 0.0% | 0.0 | 131 | 154 |
| termaid 0.14.1 | 247 | 11 | 0 | 0 | 210 | 96.5% | – | 97.9% | 87.1 | 93 | 111 |
| mermaid 13.0.0 | 234 | 24 | 0 | 0 | 234 | 100.0% | – | 100.0% | 95.2 | 211 | 256 |

### Gantt

75 inputs, 75 with a meaning from mermaid; [full summary](../scoreboard/results/gantt/summary.md).

| Tool | Rendered | Refused | Crashed | Timed out | Fits | Node labels | Edge labels | Arrows right | Score | Median ms | p95 ms |
|---|--:|--:|--:|--:|--:|--:|--:|--:|--:|--:|--:|
| vt-mermaid 0.6.1 | 72 | 3 | 0 | 0 | 72 | 99.9% | – | 96.0% | 100.0 | 8 | 12 |
| mermaid-text 0.58.0 | 25 | 50 | 0 | 0 | 25 | 34.6% | – | 33.3% | 35.2 | 8 | 12 |
| mermaid-ascii 1.6.2 | 0 | 75 | 0 | 0 | 0 | 0.0% | – | 0.0% | 0.0 | 15 | 25 |
| beautiful-mermaid 1.1.3 | 0 | 75 | 0 | 0 | 0 | 0.0% | – | 0.0% | 0.0 | 134 | 159 |
| termaid 0.14.1 | 66 | 9 | 0 | 0 | 17 | 98.5% | – | 88.0% | 83.9 | 104 | 122 |
| mermaid 13.0.0 | 72 | 3 | 0 | 0 | 72 | 99.9% | – | 96.0% | 100.0 | 216 | 254 |

### Pie

66 inputs, 63 with a meaning from mermaid; [full summary](../scoreboard/results/pie/summary.md).

| Tool | Rendered | Refused | Crashed | Timed out | Fits | Node labels | Edge labels | Arrows right | Score | Median ms | p95 ms |
|---|--:|--:|--:|--:|--:|--:|--:|--:|--:|--:|--:|
| vt-mermaid 0.6.1 | 60 | 6 | 0 | 0 | 60 | 100.0% | 100.0% | 95.2% | 100.0 | 7 | 11 |
| mermaid-text 0.58.0 | 40 | 26 | 0 | 0 | 40 | 75.5% | 75.0% | 63.5% | 75.5 | 7 | 9 |
| mermaid-ascii 1.6.2 | 0 | 66 | 0 | 0 | 0 | 0.0% | 0.0% | 0.0% | 0.0 | 14 | 21 |
| beautiful-mermaid 1.1.3 | 0 | 66 | 0 | 0 | 0 | 0.0% | 0.0% | 0.0% | 0.0 | 129 | 150 |
| termaid 0.14.1 | 55 | 11 | 0 | 0 | 55 | 99.1% | 100.0% | 84.1% | 99.5 | 88 | 103 |
| mermaid 13.0.0 | 60 | 6 | 0 | 0 | 60 | 100.0% | 100.0% | 95.2% | 100.0 | 193 | 238 |

## Tools and machine

| Tool | Version | Runs as |
|---|---|---|
| [vt-mermaid](https://github.com/vmeyet/vt-mermaid) | 0.6.1 | Rust, in-process in a child of the runner |
| [mermaid-text](https://crates.io/crates/mermaid-text) | 0.58.0 | Rust, in-process in a child of the runner |
| [mermaid-ascii](https://github.com/AlexanderGrooff/mermaid-ascii) | 1.6.2 | Go, its release binary with `--max-width` |
| [beautiful-mermaid](https://github.com/lukilabs/beautiful-mermaid) | 1.1.3 | TypeScript, `renderMermaidASCII` in Node |
| [termaid](https://github.com/fasouto/termaid) | 0.14.1 | Python, its command line with `--width` |
| [mermaid](https://github.com/mermaid-js/mermaid) | 13.0.0 | TypeScript, `mermaid.render` with `format: 'ascii'` in Node |

- Date: 2026-12-30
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

- Needs Rust (the toolchain in `rust-toolchain.toml`), `curl` and `shasum` for mermaid-ascii, Node.js with npm for beautiful-mermaid and mermaid, and Python 3 for termaid.
- `install.sh` is the only step that uses the network.
  It installs the pinned versions outside the repository, in `~/.cache/vt-scoreboard`, and checks the sha256 of mermaid-ascii and termaid.
- A tool that is not installed is skipped and keeps its last committed results.
- The run also rewrites `scoreboard/results/`, and took 9 minutes here.
- Scores do not change between runs on the same code, except for a few flowcharts that mermaid-text 0.58.0 draws differently each time; times and the machine do.
