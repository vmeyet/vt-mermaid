//! How long `render` takes on a typical diagram of each kind drawn, and on inputs built at each limit:
//! `cargo bench --bench limits`.

use std::fmt;

use divan::black_box;
use vt_mermaid::{
    Canvas, Error, MAX_BRANCHES, MAX_COMMITS, MAX_EDGES, MAX_EVENTS, MAX_MESSAGES, MAX_NODES, MAX_PARTICIPANTS, MAX_SLICES,
    MAX_SOURCE_BYTES, MAX_TASKS, MAX_TOPICS, Paint,
};

/// The widest canvas vt-canvas draws, so no input here is refused for its width.
const WIDTH: u16 = 1_000;

/// `cargo test --all-targets` runs this without `--bench`, and the inputs at the limits take seconds each.
fn main() {
    if std::env::args().any(|arg| arg == "--bench") {
        divan::main();
    }
}

fn render(source: &str) -> Result<Canvas<Paint>, Error> {
    vt_mermaid::render(black_box(source), WIDTH)
}

#[divan::bench]
fn cached() -> Result<Canvas<Paint>, Error> {
    render(include_str!("../tests/spike/cached.mmd"))
}

/// 64 KiB of edges: the parser lexes it all, then refuses it at the node limit.
#[divan::bench(sample_count = 10)]
fn source_at_the_limit() -> Result<Canvas<Paint>, Error> {
    render(&at_the_length_limit(&(0..).map(|index| format!("  n{index} --> n{}\n", index + 1)).take(5_000).collect::<String>()))
}

/// The node limit, each node with an edge but for the last 50: one more edge would be over the edge limit.
#[divan::bench(sample_count = 3, sample_size = 1)]
fn nodes_at_the_limit() -> Result<Canvas<Paint>, Error> {
    let nodes: String = (0..MAX_NODES).map(|index| format!("  n{index}[Node {index}]\n")).collect();
    let edges: String = (1..=MAX_EDGES).map(|index| format!("  n{} --> n{index}\n", (index - 1) / 2)).collect();
    render(&format!("flowchart TD\n{nodes}{edges}"))
}

/// The edge limit on 20 nodes, every node joined to five others: the grid is small and every edge crosses others.
#[divan::bench(sample_count = 3, sample_size = 1)]
fn edges_at_the_limit() -> Result<Canvas<Paint>, Error> {
    render(&dense(20))
}

/// A sideways tree of 133 nodes whose 121 leaves are 13 lines tall: about 233000 cells to route on.
#[divan::bench(sample_count = 3, sample_size = 1)]
fn area_at_the_limit() -> Result<Canvas<Paint>, Error> {
    render(&tall_tree())
}

/// The slowest input fuzzing found, a mutation of `corpus/flowchart/e2e--platform-dev-diagrams-performance-flowcharts-medium3.mmd`
/// mended where it broke mermaid's grammar: 19 subgraphs and 149 edges.
#[divan::bench(sample_count = 1, sample_size = 1)]
fn found_by_fuzzing() -> Result<Canvas<Paint>, Error> {
    render(include_str!("inputs/fuzzed-subgraphs.mmd"))
}

/// The edge limit as a chain of 100 nodes and 51 edges from its first node to its last: the most layers a link
/// passes, about 5000 places kept for links, on a grid 600 rows tall.
#[divan::bench(sample_count = 3, sample_size = 1)]
fn long_links_at_the_limit() -> Result<Canvas<Paint>, Error> {
    let chain: String = (1..100).map(|index| format!("  n{} --> n{index}\n", index - 1)).collect();
    let long: String = "  n0 --> n99\n".repeat(MAX_EDGES - 99);
    render(&format!("flowchart TD\n{chain}{long}"))
}

#[divan::bench]
fn checkout() -> Result<Canvas<Paint>, Error> {
    render(include_str!("../tests/sequence/checkout.mmd"))
}

/// Both sequence limits: every participant, and every message going from the first to the last, labelled.
#[divan::bench(sample_count = 3, sample_size = 1)]
fn sequence_at_the_limits() -> Result<Canvas<Paint>, Error> {
    render(&across(MAX_MESSAGES))
}

/// The same at 80 columns: no placement fits, so every one of them is tried before the drawing is refused.
#[divan::bench(sample_count = 3, sample_size = 1)]
fn sequence_too_wide_at_the_limits() -> Result<Canvas<Paint>, Error> {
    vt_mermaid::render(black_box(&across(MAX_MESSAGES)), 80)
}

/// Blocks nested as deep as the message limit allows, around one message.
#[divan::bench(sample_count = 3, sample_size = 1)]
fn sequence_nested_at_the_limit() -> Result<Canvas<Paint>, Error> {
    let depth = (MAX_MESSAGES - 1) / 2;
    render(&format!("sequenceDiagram\n{}  A->>B: deep\n{}", "  loop again\n".repeat(depth), "  end\n".repeat(depth)))
}

/// 64 KiB of messages: the parser reads it all, then the db refuses it at the message limit.
#[divan::bench(sample_count = 10)]
fn sequence_source_at_the_limit() -> Result<Canvas<Paint>, Error> {
    let source = format!("sequenceDiagram\n{}", "  Alice->>Bob: hello there\n".repeat(3_000));
    render(&source.chars().take(MAX_SOURCE_BYTES).collect::<String>())
}

#[divan::bench]
fn player() -> Result<Canvas<Paint>, Error> {
    render(include_str!("../tests/state/player.mmd"))
}

/// Both limits on a state diagram: every node a state, every edge a labelled transition down a tree of them.
#[divan::bench(sample_count = 3, sample_size = 1)]
fn state_at_the_limits() -> Result<Canvas<Paint>, Error> {
    let states: String = (0..MAX_NODES).map(|index| format!("  s{index} : State {index}\n")).collect();
    let transitions: String = (1..=MAX_EDGES).map(|index| format!("  s{} --> s{index} : go {index}\n", (index - 1) / 2)).collect();
    render(&format!("stateDiagram-v2\n{states}{transitions}"))
}

/// Composite states nested as deep as the node limit allows, around one state: refused as too large to route.
#[divan::bench(sample_count = 3, sample_size = 1)]
fn state_nested_at_the_limit() -> Result<Canvas<Paint>, Error> {
    let opened: String = (0..MAX_NODES - 1).map(|index| format!("  state c{index} {{\n")).collect();
    render(&format!("stateDiagram-v2\n{opened}  deep\n{}", "  }\n".repeat(MAX_NODES - 1)))
}

/// 64 KiB of transitions, whole lines only: the parser reads it all, then the db refuses it at the edge limit.
#[divan::bench(sample_count = 10)]
fn state_source_at_the_limit() -> Result<Canvas<Paint>, Error> {
    let line = "  Idle --> Busy : start work\n";
    let header = "stateDiagram-v2\n";
    render(&format!("{header}{}", line.repeat((MAX_SOURCE_BYTES - header.len()) / line.len())))
}

#[divan::bench]
fn library() -> Result<Canvas<Paint>, Error> {
    render(include_str!("../tests/class/library.mmd"))
}

/// The node and edge limits: 200 classes with a member each, 150 of them inheriting from the first ten in turn.
#[divan::bench(sample_count = 3, sample_size = 1)]
fn class_at_the_limits() -> Result<Canvas<Paint>, Error> {
    let classes: String = (0..MAX_NODES).map(|index| format!("  class C{index} {{\n    +int field{index}\n  }}\n")).collect();
    let relations: String = (0..MAX_EDGES).map(|index| format!("  C{} <|-- C{}\n", index % 10, index + 10)).collect();
    render(&format!("classDiagram\n{classes}{relations}"))
}

/// 64 KiB of attributes in one class: one box nearly 3000 rows tall.
#[divan::bench(sample_count = 10)]
fn class_source_at_the_limit() -> Result<Canvas<Paint>, Error> {
    let end = "\n  }\n";
    let source = format!("classDiagram\n  class Huge {{\n{}", "    +String attribute\n".repeat(4_000));
    render(&format!("{}{end}", source.chars().take(MAX_SOURCE_BYTES - end.len()).collect::<String>()))
}

#[divan::bench]
fn shop() -> Result<Canvas<Paint>, Error> {
    render(include_str!("../tests/er/shop.mmd"))
}

/// The node and edge limits: 200 entities with an attribute each, 150 relationships from the first ten in turn.
#[divan::bench(sample_count = 3, sample_size = 1)]
fn er_at_the_limits() -> Result<Canvas<Paint>, Error> {
    let entities: String = (0..MAX_NODES).map(|index| format!("  E{index} {{\n    int id{index} PK\n  }}\n")).collect();
    let relationships: String = (0..MAX_EDGES).map(|index| format!("  E{} ||--o{{ E{} : has\n", index % 10, index + 10)).collect();
    render(&format!("erDiagram\n{entities}{relationships}"))
}

/// The slowest input fuzzing found among ER diagrams: subgraphs named alike around relationships repeated between
/// two entities, refused as unroutable once the same edge is stuck in two placements.
#[divan::bench(sample_count = 1, sample_size = 1)]
fn er_found_by_fuzzing() -> Result<Canvas<Paint>, Error> {
    render(include_str!("inputs/fuzzed-er.mmd"))
}

/// 64 KiB of attributes in one entity: one table nearly 3000 rows tall.
#[divan::bench(sample_count = 10)]
fn er_source_at_the_limit() -> Result<Canvas<Paint>, Error> {
    let end = "\n  }\n";
    let source = format!("erDiagram\n  HUGE {{\n{}", "    string attribute PK\n".repeat(4_000));
    render(&format!("{}{end}", source.chars().take(MAX_SOURCE_BYTES - end.len()).collect::<String>()))
}

#[divan::bench]
fn services() -> Result<Canvas<Paint>, Error> {
    render(include_str!("../tests/block/services.mmd"))
}

/// The node and edge limits: 200 blocks on a grid of 10 columns, 150 edges from each block to the one under it.
#[divan::bench(sample_count = 3, sample_size = 1)]
fn block_at_the_limits() -> Result<Canvas<Paint>, Error> {
    render(&grid_of_blocks(|index| index + 10))
}

/// The same with each edge going across the grid, until the gaps between blocks have no room left for one.
#[divan::bench(sample_count = 3, sample_size = 1)]
fn block_edges_across_at_the_limits() -> Result<Canvas<Paint>, Error> {
    render(&grid_of_blocks(|index| (index * 37 + 11) % MAX_NODES))
}

/// 199 composites nested around one block.
#[divan::bench(sample_count = 3, sample_size = 1)]
fn block_nested_at_the_limit() -> Result<Canvas<Paint>, Error> {
    render(&format!("block\n{}  a\n{}", "  block\n".repeat(MAX_NODES - 1), "  end\n".repeat(MAX_NODES - 1)))
}

#[divan::bench]
fn platform() -> Result<Canvas<Paint>, Error> {
    render(include_str!("../tests/architecture/platform.mmd"))
}

/// The node and edge limits: 14 groups of 13 services and 4 junctions, in each group a row of six services and five
/// more under them, and a group under each of the first ten.
#[divan::bench(sample_count = 3, sample_size = 1)]
fn architecture_at_the_limits() -> Result<Canvas<Paint>, Error> {
    let group = |group: usize| {
        let services: String = (0..13).map(|index| format!("  service s{group}x{index}[Service {index}] in g{group}\n")).collect();
        let row: String = (1..6).map(|index| format!("  s{group}x{}:R --> L:s{group}x{index}\n", index - 1)).collect();
        let under: String = (0..5).map(|index| format!("  s{group}x{index}:B --> T:s{group}x{}\n", index + 6)).collect();
        format!("  group g{group}[Group {group}]\n{services}{row}{under}")
    };
    let groups: String = (0..14).map(group).collect();
    let between: String = (1..=10).map(|group| format!("  s{}x10:B --> T:s{group}x0\n", group - 1)).collect();
    let junctions: String = (0..4).map(|index| format!("  junction j{index}\n")).collect();
    render(&format!("architecture-beta\n{groups}{between}{junctions}"))
}

/// The node and edge limits as a tree, each service with one service right of it and one under it: too wide at
/// 1000 columns, so every placement is tried before the drawing is refused.
#[divan::bench(sample_count = 3, sample_size = 1)]
fn architecture_too_wide_at_the_limits() -> Result<Canvas<Paint>, Error> {
    let services: String = (0..MAX_NODES).map(|index| format!("  service s{index}[Service {index}]\n")).collect();
    let sides = ["R --> L", "B --> T"];
    let edges: String = (1..=MAX_EDGES).map(|index| format!("  s{}:{}:s{index}\n", (index - 1) / 2, sides[index % 2])).collect();
    render(&format!("architecture-beta\n{services}{edges}"))
}

/// Groups nested as deep as the node limit allows, around one service: refused as too large to route.
#[divan::bench(sample_count = 3, sample_size = 1)]
fn architecture_nested_at_the_limit() -> Result<Canvas<Paint>, Error> {
    let groups: String = (1..MAX_NODES - 1).map(|index| format!("  group g{index} in g{}\n", index - 1)).collect();
    render(&format!("architecture-beta\n  group g0\n{groups}  service deep in g{}\n", MAX_NODES - 2))
}

#[divan::bench]
fn brakes() -> Result<Canvas<Paint>, Error> {
    render(include_str!("../tests/requirement/brakes.mmd"))
}

/// The node and edge limits: 200 requirements with two fields each, 150 relations from the first ten in turn.
#[divan::bench(sample_count = 3, sample_size = 1)]
fn requirement_at_the_limits() -> Result<Canvas<Paint>, Error> {
    let requirements: String =
        (0..MAX_NODES).map(|index| format!("  requirement r{index} {{\n    id: {index}\n    risk: low\n  }}\n")).collect();
    let relations: String = (0..MAX_EDGES).map(|index| format!("  r{} - contains -> r{}\n", index % 10, index + 10)).collect();
    render(&format!("requirementDiagram\n{requirements}{relations}"))
}

/// 64 KiB of text in one requirement: one box nearly 2400 rows tall.
#[divan::bench(sample_count = 10)]
fn requirement_source_at_the_limit() -> Result<Canvas<Paint>, Error> {
    let end = "\n  }\n";
    let source = format!("requirementDiagram\n  requirement huge {{\n    text: {}", "some words ".repeat(8_000));
    render(&format!("{}{end}", source.chars().take(MAX_SOURCE_BYTES - end.len()).collect::<String>()))
}

#[divan::bench]
fn launch() -> Result<Canvas<Paint>, Error> {
    render(include_str!("../tests/mindmap/launch.mmd"))
}

/// The topic limit and nearly the source's: 1000 topics of about 60 bytes, every ten under one of the ten before.
#[divan::bench(sample_count = 10)]
fn mindmap_at_the_limits() -> Result<Canvas<Paint>, Error> {
    let topic = |index: usize| format!("{}topic {index:03} {}\n", " ".repeat(1 + index / 10 % 10), "words ".repeat(7));
    render(&format!("mindmap\nroot\n{}", (0..MAX_TOPICS - 1).map(topic).collect::<String>()))
}

/// Topics nested as deep as 64 KiB of indents allow.
fn nested_topics() -> String {
    format!("mindmap\n{}", (0..360).map(|indent| format!("{}a\n", " ".repeat(indent))).collect::<String>())
}

/// Too wide at 1000 columns with long connectors, drawn with short ones.
#[divan::bench(sample_count = 10)]
fn mindmap_nested_at_the_limit() -> Result<Canvas<Paint>, Error> {
    render(&nested_topics())
}

/// The same at 80 columns: too wide in every fit.
#[divan::bench(sample_count = 10)]
fn mindmap_too_wide_at_the_limits() -> Result<Canvas<Paint>, Error> {
    vt_mermaid::render(black_box(&nested_topics()), 80)
}

/// 64 KiB of text in one topic: over 800 lines.
#[divan::bench(sample_count = 10)]
fn mindmap_source_at_the_limit() -> Result<Canvas<Paint>, Error> {
    let source = format!("mindmap\n  [{}", "some words ".repeat(8_000));
    render(&format!("{}]", source.chars().take(MAX_SOURCE_BYTES - 1).collect::<String>()))
}

#[divan::bench]
fn first_renewal() -> Result<Canvas<Paint>, Error> {
    render(include_str!("../tests/journey/first-renewal.mmd"))
}

/// The task limit and nearly the source's: 1000 tasks of about 64 bytes, every ten in a section, too wide for a table.
#[divan::bench(sample_count = 10)]
fn journey_at_the_limits() -> Result<Canvas<Paint>, Error> {
    let section = |index: usize| if index.is_multiple_of(10) { "section some words\n" } else { "" };
    let task = |index: usize| format!("{}task {index:03} {}: 5: one actor, another, a third\n", section(index), "words ".repeat(3));
    vt_mermaid::render(black_box(&format!("journey\n{}", (0..MAX_TASKS).map(task).collect::<String>())), 40)
}

/// 64 KiB of text in one task's name, and of actors in another's.
#[divan::bench(sample_count = 10)]
fn journey_source_at_the_limit() -> Result<Canvas<Paint>, Error> {
    let words = "some words ".repeat(MAX_SOURCE_BYTES / 2 / 11 - 2);
    vt_mermaid::render(black_box(&format!("journey\n{words}: 5: Me\n a: 5: {}", "me,".repeat(MAX_SOURCE_BYTES / 2 / 3 - 10))), 80)
}

#[divan::bench]
fn tickets() -> Result<Canvas<Paint>, Error> {
    render(include_str!("../tests/pie/tickets.mmd"))
}

/// The slice limit and nearly the source's: 1000 slices of about 60 bytes, their labels wrapped.
#[divan::bench(sample_count = 10)]
fn pie_at_the_limits() -> Result<Canvas<Paint>, Error> {
    let slice = |index: usize| format!("  \"slice {index:03} {}\": {index}.5\n", "words ".repeat(6));
    vt_mermaid::render(black_box(&format!("pie showData\n{}", (0..MAX_SLICES).map(slice).collect::<String>())), 40)
}

/// 64 KiB of text in one label.
#[divan::bench(sample_count = 10)]
fn pie_source_at_the_limit() -> Result<Canvas<Paint>, Error> {
    vt_mermaid::render(black_box(&format!("pie\n\"{}\": 1", "some words ".repeat(MAX_SOURCE_BYTES / 11 - 2))), 80)
}

#[divan::bench]
fn releases() -> Result<Canvas<Paint>, Error> {
    render(include_str!("../tests/timeline/releases.mmd"))
}

/// The event limit as 38 periods side by side, as many as fit across 1000 columns, each over 25 events.
#[divan::bench(sample_count = 3, sample_size = 1)]
fn timeline_across_at_the_limit() -> Result<Canvas<Paint>, Error> {
    let events = ": an event of a few words that wraps\n".repeat(25);
    render(&format!("timeline\n{}", (0..38).map(|index| format!("  period {index}\n{events}")).collect::<String>()))
}

/// The event limit as 500 periods of one event: too wide across, so drawn down.
#[divan::bench(sample_count = 3, sample_size = 1)]
fn timeline_down_at_the_limit() -> Result<Canvas<Paint>, Error> {
    render(&format!("timeline\n{}", (0..MAX_EVENTS / 2).map(|index| format!("  period {index} : an event\n")).collect::<String>()))
}

#[divan::bench]
fn release() -> Result<Canvas<Paint>, Error> {
    render(include_str!("../tests/git/release.mmd"))
}

/// The commit and branch limits: a commit on each branch, then tagged commits on each in turn, each merged into
/// `main`; too wide across, so drawn down.
#[divan::bench(sample_count = 3, sample_size = 1)]
fn git_at_the_limits() -> Result<Canvas<Paint>, Error> {
    let branches: String = (1..MAX_BRANCHES).map(|index| format!("  branch b{index}\n  commit\n")).collect();
    let merges: String = (0..(MAX_COMMITS - MAX_BRANCHES) / 2)
        .map(|index| {
            let branch = index % (MAX_BRANCHES - 1) + 1;
            format!("  checkout b{branch}\n  commit id: \"c{index}\" tag: \"t{index}\"\n  checkout main\n  merge b{branch}\n")
        })
        .collect();
    render(&format!("gitGraph\n  commit\n{branches}{merges}"))
}

#[divan::bench]
fn plan() -> Result<Canvas<Paint>, Error> {
    render(include_str!("../tests/gantt/plan.mmd"))
}

/// The task limit: each task after the one before, weekends excluded, a section every 50 and a critical task every 7;
/// 200 columns wide, as 1000 rows of 1000 columns are over the canvas's cells.
#[divan::bench(sample_count = 3, sample_size = 1)]
fn gantt_at_the_limit() -> Result<Canvas<Paint>, Error> {
    let tasks: String = (1..MAX_TASKS)
        .map(|index| {
            let section = if index % 50 == 0 { format!("  section Part {index}\n") } else { String::new() };
            let tag = if index % 7 == 0 { "crit, " } else { "" };
            format!("{section}  Task {index} : {tag}t{index}, after t{}, 2d\n", index - 1)
        })
        .collect();
    vt_mermaid::render(black_box(&format!("gantt\n  excludes weekends\n  Task 0 : t0, 2014-01-01, 1d\n{tasks}")), 200)
}

/// A task over 7500 years with a day excluded: once, or every year as its format writes none.
#[divan::bench(args = ["YYYY-MM-DD", "MM-DD"], sample_count = 3, sample_size = 1)]
fn gantt_over_long_excludes(format: &str) -> Result<Canvas<Paint>, Error> {
    render(&format!("gantt\n  dateFormat {format}\n  excludes 2014-01-10 01-10\n  Long : 2014-01-06, 90000M\n"))
}

/// A source filled to 64 KiB by repeating `mark` between `before` and `after`.
#[derive(Debug, Clone, Copy)]
struct Hostile {
    before: &'static str,
    mark: &'static str,
    after: &'static str,
}

impl fmt::Display for Hostile {
    fn fmt(&self, out: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(out, "{} {:?}", self.before.split_whitespace().next().unwrap_or_default(), self.mark)
    }
}

/// Marks a scanner looks ahead from, the first an ordinary letter to compare with: searching again from each mark took
/// 0.1 to 10 s, so any of them far over the first grows faster than its source again.
const HOSTILE: [Hostile; 18] = [
    Hostile { before: "flowchart TD\n  a[\"", mark: "x", after: "\"]\n" },
    Hostile { before: "flowchart TD\n  a[\"", mark: "&", after: "\"]\n" },
    Hostile { before: "flowchart TD\n  a[\"", mark: "<", after: "\"]\n" },
    Hostile { before: "flowchart TD\n  a[\"", mark: "<b", after: "\"]\n" },
    Hostile { before: "flowchart TD\n  ", mark: "%%{a:\"}%%", after: "\n  a --> b\n" },
    Hostile { before: "flowchart TD\n  a --> b\n", mark: "  \n", after: "" },
    Hostile { before: "flowchart TD\n  a -. x", mark: ".", after: "x .-> b\n" },
    Hostile { before: "stateDiagram-v2\n  A --> A : ", mark: "<b>x</b> y ", after: "\n" },
    Hostile { before: "mindmap\n  a[", mark: "<", after: "]\n" },
    Hostile { before: "pie\n  ", mark: "%%{\n", after: "\"a\": 1\n" },
    Hostile { before: "journey\n  a: 5: ", mark: "a,", after: "\n" },
    Hostile { before: "sequenceDiagram\n  A->>B: ", mark: "a b", after: "\n" },
    Hostile { before: "classDiagram\n  A : ", mark: ":", after: "\n" },
    Hostile { before: "classDiagram\n  class A {\n    ", mark: "~", after: "\n  }\n" },
    Hostile { before: "erDiagram\n  A ||--o{ B : ", mark: "#", after: "\n" },
    Hostile { before: "erDiagram\n  A {\n    ", mark: "{", after: "\n  }\n" },
    Hostile { before: "gantt\n  dateFormat ", mark: "x", after: "\n  T : a, 2024-01-01, 1d\n" },
    Hostile { before: "gantt\n  dateFormat ", mark: "[", after: "\n  T : a, 2024-01-01, 1d\n" },
];

#[divan::bench(args = HOSTILE, sample_count = 5)]
fn hostile_mark(hostile: Hostile) -> Result<Canvas<Paint>, Error> {
    let Hostile { before, mark, after } = hostile;
    let marks = mark.repeat((MAX_SOURCE_BYTES - before.len() - after.len()) / mark.len());
    render(&format!("{before}{marks}{after}"))
}

fn grid_of_blocks(target: impl Fn(usize) -> usize) -> String {
    let blocks: String = (0..MAX_NODES).map(|index| format!("  b{index}[\"Block {index}\"]\n")).collect();
    let edges: String = (0..MAX_EDGES).map(|index| format!("  b{index} --> b{}\n", target(index))).collect();
    format!("block\n  columns 10\n{blocks}{edges}")
}

fn across(messages: usize) -> String {
    let participants: String = (0..MAX_PARTICIPANTS).map(|index| format!("  participant p{index} as Participant {index}\n")).collect();
    let last = MAX_PARTICIPANTS - 1;
    let body: String = (0..messages).map(|index| format!("  p0->>p{last}: message {index} crossing every lifeline\n")).collect();
    format!("sequenceDiagram\n{participants}{body}")
}

fn at_the_length_limit(body: &str) -> String {
    let source = format!("flowchart TD\n{body}");
    source.chars().take(MAX_SOURCE_BYTES).collect()
}

fn dense(nodes: usize) -> String {
    let edges: String = (0..MAX_EDGES)
        .map(|index| {
            let from = index % nodes;
            format!("  n{from} --> n{}\n", (from + 1 + index / nodes * 7) % nodes)
        })
        .collect();
    format!("flowchart TD\n{edges}")
}

fn tall_tree() -> String {
    let label = vec!["n".repeat(30); 13].join("<br>");
    let leaves = (12..133).map(|leaf| (1 + (leaf - 12) / 11, leaf));
    let edges: String =
        (1..12).map(|child| (0, child)).chain(leaves).map(|(parent, child)| format!("  n{parent} --> n{child}\n")).collect();
    let nodes: String = (0..133).map(|index| format!("  n{index}[{label}]\n")).collect();
    format!("flowchart LR\n{nodes}{edges}")
}
