//! vt-mermaid built for WebAssembly: [`render`] draws a Mermaid diagram and hands it back as JSON.
//!
//! A drawing is its rows, top to bottom, each a list of runs: cells side by side with the same role, colours and
//! emphasis.
//!
//! ```json
//! { "rows": [[{ "text": "┏━━━┓", "role": "node", "colour": "#2f9e44" }, { "text": "Storage", "role": "label", "bold": true }]] }
//! ```
//!
//! `role` is `plain`, `node`, `edge`, `label`, `group`, `code`, text inside `<code>` in a label, `grid`, a gantt chart's
//! date lines, to draw fainter than an `edge`, `done`, `active` or
//! `critical`, a gantt chart's bar in that state, or `series`, a branch of a git graph or of a mindmap, a section of a timeline
//! or of a journey, a journey's actor, or a pie chart's slice; the caller maps each to a colour.
//! `series` is there only with the role of that name: the part's number, from 0 and under 12, for a colour of its own.
//! A caller with fewer colours takes it modulo their count, and draws a part without a colour as a `label`.
//! `colour` and `fill` are there, `#rrggbb`, only where the source's styles set the cells' colour and the colour
//! behind them; the caller draws them instead of the role's.
//! `bold`, `italic`, `strikethrough` and `underline` are there, `true`, only on text a label's markup sets so.
//! `url` is there only on the cells of a node a `click` links to a URL: the index of that URL in `urls`, the drawing's
//! URLs each written once, so a long URL on many cells stays one string; the caller may write them as an OSC 8
//! hyperlink.
//! A URL holds no control character, and none of the `javascript:`, `data:` or `vbscript:` URLs mermaid blanks.
//! Each is left out where unset, and `urls` where the drawing links nothing, to keep the JSON small.
//!
//! ```json
//! { "rows": [[{ "text": "┌───┐", "role": "node", "url": 0 }]], "urls": ["https://example.com"] }
//! ```
//!
//! A diagram not drawn is the kind of error and its message.
//!
//! ```json
//! { "error": "too-wide", "message": "the drawing needs 120 columns, more than the 100 allowed" }
//! ```
//!
//! `error` is one of:
//! - `unsupported`: a Mermaid kind not drawn as text yet;
//! - `invalid`: the source does not parse;
//! - `too-wide`: the drawing does not fit the width;
//! - `limit`: the source is over a bound on its size, its nodes, edges, participants, messages, timeline events, git
//!   commits or branches, gantt or journey tasks, pie slices, mindmap topics, block columns or a link's URL, or the work to lay it
//!   out and route it, or to walk the days a gantt chart excludes, kept to 800000 steps here, 0.15 to 0.35 s;
//! - `unroutable`: two nodes have no path between them;
//! - `other`: a refusal newer than this list.
//!
//! Texts and messages quote the source, which is untrusted: strip control characters before they reach a terminal.

use serde_json::{Value, json};
use vt_mermaid::{Canvas, Error, GlyphSet, Paint, Role, Run, Settings};
use wasm_bindgen::prelude::wasm_bindgen;

/// The host cannot interrupt a call, so its layout and routing, or its walk over excluded days, is bounded; every
/// diagram of the corpus takes fewer steps, as a test holds.
const STEPS_PER_CALL: usize = 800_000;

/// Draws the diagram in `source` no wider than `width` columns, as the JSON the crate's doc describes.
#[wasm_bindgen]
pub fn render(source: &str, width: u32) -> String {
    match vt_mermaid::render_with(source, settings(width)) {
        Ok(canvas) => drawn(&canvas),
        Err(error) => refused(&error),
    }
    .to_string()
}

fn settings(width: u32) -> Settings {
    Settings::new(u16::try_from(width).unwrap_or(u16::MAX)).max_steps(STEPS_PER_CALL)
}

fn drawn(canvas: &Canvas<Paint>) -> Value {
    let rows: Vec<Vec<Run<Paint>>> = canvas.rows(GlyphSet::Unicode).collect();
    let urls = urls(&rows);
    let rows: Vec<Vec<Value>> = rows.iter().map(|row| row.iter().map(|run| run_json(run, &urls)).collect()).collect();
    if urls.is_empty() { json!({ "rows": rows }) } else { json!({ "rows": rows, "urls": urls }) }
}

/// Each URL the runs link to once, in the order first met.
fn urls(rows: &[Vec<Run<Paint>>]) -> Vec<&str> {
    let mut urls: Vec<&str> = Vec::new();
    for url in rows.iter().flatten().filter_map(|run| run.url.as_deref()) {
        if !urls.contains(&url) {
            urls.push(url);
        }
    }
    urls
}

fn run_json(run: &Run<Paint>, urls: &[&str]) -> Value {
    let paint = run.role;
    let mut json = json!({ "text": run.text, "role": role_name(paint.role) });
    if let Role::Series(number) = paint.role {
        json["series"] = Value::from(number);
    }
    if let Some(colour) = paint.colour {
        json["colour"] = Value::String(colour.to_string());
    }
    if let Some(fill) = paint.fill {
        json["fill"] = Value::String(fill.to_string());
    }
    if let Some(index) = run.url.as_deref().and_then(|url| urls.iter().position(|known| *known == url)) {
        json["url"] = Value::from(index);
    }
    let emphasis = run.emphasis;
    let flags = [
        ("bold", emphasis.is_bold()),
        ("italic", emphasis.is_italic()),
        ("strikethrough", emphasis.is_strikethrough()),
        ("underline", emphasis.is_underline()),
    ];
    for (name, set) in flags {
        if set {
            json[name] = Value::Bool(true);
        }
    }
    json
}

fn refused(error: &Error) -> Value {
    json!({ "error": error_kind(error), "message": error.to_string() })
}

fn role_name(role: Role) -> &'static str {
    match role {
        Role::Node => "node",
        Role::Edge => "edge",
        Role::Label => "label",
        Role::Group => "group",
        Role::Code => "code",
        Role::Grid => "grid",
        Role::Done => "done",
        Role::Active => "active",
        Role::Critical => "critical",
        Role::Series(_) => "series",
        _ => "plain",
    }
}

fn error_kind(error: &Error) -> &'static str {
    match error {
        Error::Unsupported { .. } => "unsupported",
        Error::Invalid { .. } => "invalid",
        Error::TooWide { .. } => "too-wide",
        error if error.is_limit() => "limit",
        Error::Unroutable { .. } => "unroutable",
        _ => "other",
    }
}

#[cfg(test)]
mod tests {
    use std::fs;
    use std::path::{Path, PathBuf};

    use super::*;
    use vt_mermaid::{
        MAX_BRANCHES, MAX_COMMITS, MAX_EDGES, MAX_EVENTS, MAX_NODES, MAX_SLICES, MAX_SOURCE_BYTES, MAX_TASKS, MAX_TOPICS, MAX_URL_BYTES,
        MAX_WIDTH,
    };

    /// Widths the corpus is drawn at, from narrow to wide, with those where it takes the most steps: 45 and 100.
    const CORPUS_WIDTHS: [u32; 7] = [40, 45, 60, 80, 100, 120, 160];

    fn rendered(source: &str, width: u32) -> Value {
        serde_json::from_str(&render(source, width)).unwrap()
    }

    /// Each row of a drawing as its runs, each run its role and its text.
    fn rows(drawing: &Value) -> Vec<Vec<(&str, &str)>> {
        drawing["rows"]
            .as_array()
            .unwrap()
            .iter()
            .map(|row| row.as_array().unwrap().iter().map(|run| (run["role"].as_str().unwrap(), run["text"].as_str().unwrap())).collect())
            .collect()
    }

    #[test]
    fn a_drawn_diagram_is_its_rows_with_each_row_its_runs_joined() {
        let source = "flowchart LR\n  A --> B";
        let drawing = rendered(source, 80);

        let lines: Vec<String> = rows(&drawing).iter().map(|row| row.iter().map(|&(_, text)| text).collect()).collect();

        let canvas = vt_mermaid::render(source, 80).unwrap();
        assert_eq!(lines, canvas.lines(GlyphSet::Unicode).collect::<Vec<_>>());
    }

    #[test]
    fn a_flowchart_names_the_role_of_its_nodes_edges_labels_and_blanks() {
        let drawing = rendered("flowchart LR\n  A --> B", 80);

        let mut roles: Vec<&str> = rows(&drawing).concat().into_iter().map(|(role, _)| role).collect();
        roles.sort_unstable();
        roles.dedup();
        assert_eq!(roles, ["edge", "label", "node", "plain"]);
    }

    #[test]
    fn a_group_frame_is_named_group() {
        let drawing = rendered("flowchart LR\n  subgraph S\n    A\n  end", 80);

        assert!(rows(&drawing).concat().iter().any(|&(role, _)| role == "group"));
    }

    #[test]
    fn runs_side_by_side_in_a_row_without_markup_have_different_roles() {
        let drawing = rendered("flowchart TD\n  A -->|go| B --> C", 80);

        for row in rows(&drawing) {
            assert!(row.windows(2).all(|pair| pair[0].0 != pair[1].0), "{row:?}");
        }
    }

    #[test]
    fn a_run_says_bold_or_italic_only_where_a_label_sets_it() {
        let drawing = rendered("flowchart LR\n  A[\"<b>bold</b> <i>it</i> <b><i>both</i></b> plain\"]", 80);

        let runs: Vec<&Value> = drawing["rows"][1].as_array().unwrap().iter().collect();
        let styled: Vec<(&str, Option<&Value>, Option<&Value>)> = runs
            .iter()
            .filter(|run| run["role"] == "label")
            .map(|run| (run["text"].as_str().unwrap(), run.get("bold"), run.get("italic")))
            .collect();
        let yes = Some(&Value::Bool(true));
        assert_eq!(
            styled,
            [("bold", yes, None), (" ", None, None), ("it", None, yes), (" ", None, None), ("both", yes, yes), (" plain", None, None)]
        );
    }

    #[test]
    fn a_run_says_strikethrough_or_underline_only_where_a_label_sets_it() {
        let drawing = rendered("flowchart LR\n  A[\"<s>old</s> <u>new</u> plain\"]", 80);

        let runs: Vec<&Value> = drawing["rows"][1].as_array().unwrap().iter().filter(|run| run["role"] == "label").collect();
        assert_eq!(
            runs,
            [
                &json!({ "text": "old", "role": "label", "strikethrough": true }),
                &json!({ "text": " ", "role": "label" }),
                &json!({ "text": "new", "role": "label", "underline": true }),
                &json!({ "text": " plain", "role": "label" }),
            ]
        );
    }

    #[test]
    fn text_inside_code_tags_is_named_code_and_keeps_its_bold() {
        let drawing = rendered("flowchart LR\n  A[\"run <b><code>make</code></b>\"]", 80);

        let code: Vec<&Value> = drawing["rows"][1].as_array().unwrap().iter().filter(|run| run["role"] == "code").collect();
        assert_eq!(code, [&json!({ "text": "make", "role": "code", "bold": true })]);
    }

    #[test]
    fn a_run_carries_the_colours_a_style_sets_and_no_other_does() {
        let drawing = rendered("flowchart LR\n  A --> B\n  style B fill:#ffc9c9,stroke:#e03131,color:#1a1a1a", 80);

        let label = |text: &str| drawing["rows"][1].as_array().unwrap().iter().find(|run| run["text"] == text).unwrap().clone();
        assert_eq!(label("A"), json!({ "text": "A", "role": "label" }));
        assert_eq!(label("B"), json!({ "text": "B", "role": "label", "colour": "#1a1a1a", "fill": "#ffc9c9" }));
        assert!(drawing["rows"][0].as_array().unwrap().iter().any(|run| run["colour"] == "#e03131" && run["role"] == "node"));
    }

    #[test]
    fn a_run_carries_the_index_of_the_url_a_click_links_its_node_to_and_no_other_does() {
        let drawing = rendered("flowchart LR\n  A --> B --> C\n  click C \"https://c.example\"\n  click B \"https://b.example\"", 80);

        let label = |text: &str| drawing["rows"][1].as_array().unwrap().iter().find(|run| run["text"] == text).unwrap().clone();
        assert_eq!(drawing["urls"], json!(["https://b.example", "https://c.example"]));
        assert_eq!(label("A"), json!({ "text": "A", "role": "label" }));
        assert_eq!(label("B"), json!({ "text": "B", "role": "label", "url": 0 }));
        assert_eq!(label("C"), json!({ "text": "C", "role": "label", "url": 1 }));
    }

    #[test]
    fn a_drawing_linking_nothing_has_no_urls() {
        assert_eq!(rendered("flowchart LR\n  A --> B", 80).get("urls"), None);
    }

    #[test]
    fn the_longest_url_on_every_node_is_written_once() {
        let url = format!("https://{}", "a".repeat(MAX_URL_BYTES - 8));
        let ids: Vec<String> = (0..MAX_NODES).map(|index| format!("n{index}")).collect();
        let source = format!("flowchart TD\n  {}\n  click {} \"{url}\"", ids.join(" & "), ids.join(","));

        let json = render(&source, MAX_WIDTH.into());

        assert_eq!(json.matches(url.as_str()).count(), 1, "{}", &json[..json.len().min(200)]);
        let unlinked = render(&format!("flowchart TD\n  {}", ids.join(" & ")), MAX_WIDTH.into());
        assert!(json.len() < unlinked.len() * 2 + MAX_URL_BYTES, "{} bytes against {}", json.len(), unlinked.len());
    }

    #[test]
    fn a_link_over_the_url_limit_is_a_limit() {
        let source = format!("flowchart LR\n  A\n  click A \"https://{}\"", "a".repeat(MAX_URL_BYTES));

        assert_eq!(rendered(&source, 80)["error"], "limit");
    }

    #[test]
    fn a_kind_not_drawn_is_unsupported_with_the_library_message() {
        assert_eq!(
            rendered("xychart-beta\n  bar [1, 2]", 80),
            json!({ "error": "unsupported", "message": "xychart-beta diagrams are not drawn as text yet" })
        );
    }

    #[test]
    fn a_source_that_does_not_parse_is_invalid() {
        assert_eq!(rendered("flowchart LR\n  A -->", 80)["error"], "invalid");
    }

    #[test]
    fn a_drawing_wider_than_the_width_is_too_wide() {
        let source = "sequenceDiagram\n  participant A\n  participant B\n  participant C\n  participant D";

        assert_eq!(
            rendered(source, 10),
            json!({ "error": "too-wide", "message": "the drawing needs 15 columns, more than the 10 allowed" })
        );
    }

    #[test]
    fn a_source_over_the_byte_limit_is_a_limit() {
        let source = format!("flowchart LR\n%%{}", "x".repeat(MAX_SOURCE_BYTES));

        assert_eq!(rendered(&source, 80)["error"], "limit");
    }

    #[test]
    fn a_flowchart_over_the_node_limit_is_a_limit() {
        let source = format!("flowchart TD\n{}", (0..=MAX_NODES).map(|index| format!("  n{index}\n")).collect::<String>());

        assert_eq!(rendered(&source, 80)["error"], "limit");
    }

    #[test]
    fn a_timeline_over_the_event_limit_is_a_limit() {
        let source = format!("timeline\n{}", "  period : event\n".repeat(MAX_EVENTS / 2 + 1));

        assert_eq!(rendered(&source, 80)["error"], "limit");
    }

    #[test]
    fn a_mindmap_over_the_topic_limit_is_a_limit() {
        let source = format!("mindmap\nroot\n{}", " topic\n".repeat(MAX_TOPICS));

        assert_eq!(rendered(&source, 80)["error"], "limit");
    }

    #[test]
    fn a_journey_over_the_task_limit_is_a_limit() {
        let source = format!("journey\n{}", " task: 5: Me\n".repeat(MAX_TASKS + 1));

        assert_eq!(rendered(&source, 80)["error"], "limit");
    }

    #[test]
    fn a_pie_chart_over_the_slice_limit_is_a_limit() {
        let source = format!("pie\n{}", (0..=MAX_SLICES).map(|index| format!("\"{index}\": 1\n")).collect::<String>());

        assert_eq!(rendered(&source, 80)["error"], "limit");
    }

    #[test]
    fn a_git_graph_over_the_commit_limit_is_a_limit() {
        let source = format!("gitGraph\n{}", "  commit\n".repeat(MAX_COMMITS + 1));

        assert_eq!(rendered(&source, 80)["error"], "limit");
    }

    #[test]
    fn a_git_graph_over_the_branch_limit_is_a_limit() {
        let source = format!("gitGraph\n{}", (0..MAX_BRANCHES).map(|index| format!("  branch b{index}\n")).collect::<String>());

        assert_eq!(rendered(&source, 80)["error"], "limit");
    }

    #[test]
    fn a_gantt_chart_over_the_task_limit_is_a_limit() {
        let source = format!("gantt\n  first : 2014-01-01, 1d\n{}", "  next : 1d\n".repeat(MAX_TASKS));

        assert_eq!(rendered(&source, 80)["error"], "limit");
    }

    #[test]
    fn a_gantt_chart_names_the_state_of_each_bar() {
        let drawing = rendered("gantt\n  a : done, 2014-01-01, 1d\n  b : active, 1d\n  c : crit, 1d", 80);

        let roles: Vec<&str> = rows(&drawing).concat().into_iter().map(|(role, _)| role).collect();
        assert!(["done", "active", "critical"].iter().all(|state| roles.contains(state)), "{roles:?}");
    }

    #[test]
    fn a_branch_a_section_and_an_actor_have_their_numbers() {
        let numbered = |source: &str| -> Vec<(String, u64)> {
            let drawing = rendered(source, 80);
            let runs = drawing["rows"].as_array().unwrap().iter().flat_map(|row| row.as_array().unwrap());
            let named = runs.filter(|run| run["role"] == "series" && run["text"].as_str().unwrap().starts_with(char::is_alphabetic));
            named.map(|run| (run["text"].as_str().unwrap().to_owned(), run["series"].as_u64().unwrap())).collect()
        };

        assert_eq!(numbered("gitGraph\n  commit\n  branch dev\n  commit"), [("main".to_owned(), 0), ("dev".to_owned(), 1)]);
        assert_eq!(numbered("mindmap\n  root\n    A\n    B"), [("A".to_owned(), 0), ("B".to_owned(), 1)]);
        assert_eq!(numbered("journey\n  section S\n  a: 3: Me"), [("S".to_owned(), 0), ("Me".to_owned(), 1)]);
        assert!(!render("flowchart LR\n  A --> B", 80).contains("series"));
    }

    #[test]
    fn a_block_diagram_over_the_column_limit_is_a_limit() {
        assert_eq!(rendered("block\n  columns 251\n  a", 80)["error"], "limit");
    }

    #[test]
    fn a_diagram_taking_more_work_than_a_call_is_given_is_a_limit() {
        let source = include_str!("../../benches/inputs/fuzzed-subgraphs.mmd");

        assert_eq!(rendered(source, 1_000)["error"], "limit");
    }

    #[test]
    fn a_gantt_chart_walking_more_excluded_days_than_a_call_gets_steps_is_a_limit() {
        let lasting = |months| format!("gantt\n  dateFormat YYYY-MM-DD\n  excludes 2014-01-10\n  Long : 2014-01-06, {months}M\n");

        assert!(rendered(&lasting(26_000), 80).get("rows").is_some());
        assert_eq!(rendered(&lasting(27_000), 80)["error"], "limit");
        assert!(vt_mermaid::render(&lasting(27_000), 80).is_ok());
    }

    /// Each file of the corpus with its source, in name order.
    fn corpus() -> Vec<(PathBuf, String)> {
        let root = fs::read_dir(Path::new(env!("CARGO_MANIFEST_DIR")).join("../corpus")).unwrap();
        let kinds = root.map(|entry| entry.unwrap().path()).filter(|path| path.is_dir());
        let mut paths: Vec<PathBuf> = kinds.flat_map(|kind| fs::read_dir(kind).unwrap()).map(|file| file.unwrap().path()).collect();
        paths.sort();
        paths.into_iter().map(|path| (path.clone(), fs::read_to_string(path).unwrap())).collect()
    }

    /// The corpus files refused at `width` for taking more steps than a call gets.
    fn too_complex_at(corpus: &[(PathBuf, String)], width: u32) -> Vec<String> {
        corpus
            .iter()
            .filter(|(_, source)| matches!(vt_mermaid::render_with(source, settings(width)), Err(Error::TooComplex)))
            .map(|(path, _)| format!("{} at {width} columns", path.display()))
            .collect()
    }

    #[test]
    fn every_corpus_diagram_takes_fewer_steps_than_a_call_gets() {
        let files = &corpus();

        let too_complex: Vec<String> = std::thread::scope(|scope| {
            let per_width = CORPUS_WIDTHS.map(|width| scope.spawn(move || too_complex_at(files, width)));
            per_width.into_iter().flat_map(|handle| handle.join().unwrap()).collect()
        });

        assert_eq!(too_complex, [""; 0]);
    }

    #[test]
    fn an_edge_walled_in_whatever_the_placement_is_unroutable() {
        let edges_between_twenty_nodes: String =
            (0..MAX_EDGES).map(|index| format!("  n{} --> n{}\n", index % 20, (index % 20 + 1 + index / 20 * 7) % 20)).collect();

        assert_eq!(rendered(&format!("flowchart TD\n{edges_between_twenty_nodes}"), 80)["error"], "unroutable");
    }

    #[test]
    fn a_width_past_what_the_library_takes_draws_as_its_widest() {
        let sideways_chain =
            format!("flowchart LR\n{}", (1..60).map(|index| format!("  n{} --> n{index}\n", index - 1)).collect::<String>());

        assert_eq!(render(&sideways_chain, 70_000), render(&sideways_chain, MAX_WIDTH.into()));
    }
}
