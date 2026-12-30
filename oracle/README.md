# Oracle

What mermaid itself makes of each [corpus](../corpus/README.md) input, recorded so the Rust side compares against it offline.
It runs by hand, never from `cargo test`.

## Run

```sh
npm ci --prefix oracle --ignore-scripts
node oracle/oracle.mjs corpus oracle/results
cargo test --lib agreement  # vt-mermaid's parsers against the results, levels A and B
```

The agreement tests fail on any input where vt-mermaid's parser and mermaid differ.

`mermaid` is pinned to `12.4.1`, the release the corpus was harvested from, and `package-lock.json` pins the rest.
`jsdom` gives mermaid the window its label sanitizer (DOMPurify) needs; without it, flowcharts fail to parse in Node.
[`mermaid.mjs`](mermaid.mjs) loads mermaid that way and names the corpus kind of an input, for both [`harvest.mjs`](harvest.mjs) and [`oracle.mjs`](oracle.mjs).

## Results

| File | Level | Holds |
|---|---|---|
| [`results/parse.json`](results/parse.json) | A | For every input: `accepted`, the diagram `kind` mermaid detected, and on rejection the `error` |
| [`results/flowchart.json`](results/flowchart.json) | B | Direction, nodes (id, text, shape, classes given, own styles), edges (ends, arrow type, stroke, length, text), subgraphs (id, title, nodes, direction, classes given) and the classes defined |
| [`results/sequence.json`](results/sequence.json) | B | Actors (id, name, description, type, box), messages in order (ends, text, line type by name, note placement, activation) and boxes |
| [`results/state.json`](results/state.json) | B | The direction, the nodes and edges mermaid's renderer is handed (see below) and the classes defined |
| [`results/class.json`](results/class.json) | B | Direction, classes (id, generic type, label, annotations, attributes and methods with visibility, name, classifier, parameters and return type, namespace, style classes given, styles applied), namespaces (id, label, parent, classes, notes), relations (ends, relation type at each end, line type, the label at each end and in the middle), notes (id, class, text, namespace) and the style classes defined |
| [`results/er.json`](results/er.json) | B | Direction, entities (name, id, label, alias, attributes with type, name, keys and comment, classes given, own styles), relationships (ends, role, cardinality at each end, identifying or not), subgraphs (id, title, entities, direction, classes given, own styles) and the classes defined |
| [`results/block.json`](results/block.json) | B | The root's columns, blocks nested as written (id, label, type, width in columns, columns, block arrow directions, children, classes given, own styles), edges (ends, label, arrow type at each end, thickness, pattern) and the classes defined |
| [`results/architecture.json`](results/architecture.json) | B | Groups (id, icon, title, parent group), services (id, icon, icon text, title, group), junctions (id, group), edges (each end's id, side, arrow and `{group}` modifier, title) and alignments (row or column, members) |
| [`results/timeline.json`](results/timeline.json) | B | Direction, title, sections in order, and periods (section, text, events in order) |
| [`results/git.json`](results/git.json) | B | Direction, title, branches in the order drawn, and commits in order (id, message, branch, parents, type, the type a merge names, tags) |
| [`results/gantt.json`](results/gantt.json) | B | Title, axis format, tick interval, weekday, sections, and tasks in order (id, name, section, start, end, end drawn, tags), or the error `getTasks` throws working their dates out |
| [`results/requirement.json`](results/requirement.json) | B | Direction, requirements (name, type, id, text, risk, verification method), elements (name, type, doc ref) and relations in order (type, ends) |
| [`results/journey.json`](results/journey.json) | B | Title, sections in order, and tasks (section, name, score, actors in order) |
| [`results/pie.json`](results/pie.json) | B | Title, `showData`, and slices in order (label, value), one per label |
| [`results/mindmap.json`](results/mindmap.json) | B | Topics in order, each after its parent (id, text, shape, the index of its parent, icon, class) |

- Level B holds the diagram db of every accepted input of that kind.
- State nodes are states, start and end dots, choices, forks, joins, notes and their groups, composites and their concurrent regions (id, shape, label, further descriptions, parent, direction, note position, classes given, own styles); edges are transitions and note links (ends, label, arrowhead).
  The region after a composite's last `--` has a random id in mermaid, renamed `id-<n>` in the order it appears.
- Block diagrams are what mermaid's block renderer lays out: a composite without a name and a `space` have a random id, renamed the same way; `space:<n>` is n blocks, `<id>-0` to `<id>-<n-1>`.
- A git graph's commit without an id gets `<seq>-<7 random hex digits>` in mermaid, renamed `id-<n>` the same way.
- A gantt's dates are in milliseconds since 1970 UTC: [`mermaid.mjs`](mermaid.mjs) sets `TZ=UTC` and stops the clock at 1970-01-01, so the dates a `dateFormat` leaves out, which dayjs takes from today, are the same on every day.
- A requirement diagram's title is left out: only the front matter holds one, which mermaid hands the db when it renders, never when it parses.
- Styles and classes are left out but in flowcharts and in state, class, ER and block diagrams, as are links, clicks and the styles of flowchart links everywhere.
- A class diagram's styles are those of its `style` statements and of each `classDef` read once a class is given it, in the order mermaid applies them.
- A run is deterministic: the same corpus gives the same files.

## Safety

The corpus is untrusted input.
The oracle only calls `mermaid.parse` and reads the diagram db: nothing is rendered, fetched or written outside `results/`.
jsdom runs no scripts and loads no resources in its default configuration, which is the one used.
`zenuml` is a separate mermaid package that is not loaded, so mermaid rejects every `zenuml` input.
