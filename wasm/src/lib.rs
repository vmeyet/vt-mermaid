//! vt-mermaid built for WebAssembly: [`render`] draws a Mermaid diagram and hands it back as JSON.
//!
//! A drawing is its rows, top to bottom, each a list of runs: cells side by side with the same role.
//!
//! ```json
//! { "rows": [[{ "text": "┌───┐", "role": "node" }, { "text": "  ", "role": "plain" }]] }
//! ```
//!
//! `role` is `plain`, `node`, `edge`, `label` or `group`; the caller maps each to a colour.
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
//! - `limit`: the source is over a bound on its size, its nodes, edges, participants or messages, or the work to route it;
//! - `unroutable`: two nodes have no path between them;
//! - `other`: a refusal newer than this list.
//!
//! Texts and messages quote the source, which is untrusted: strip control characters before they reach a terminal.

use serde_json::{Value, json};
use vt_mermaid::{Canvas, Error, GlyphSet, Role};
use wasm_bindgen::prelude::wasm_bindgen;

/// Draws the diagram in `source` no wider than `width` columns, as the JSON the crate's doc describes.
#[wasm_bindgen]
pub fn render(source: &str, width: u32) -> String {
    let max_width = u16::try_from(width).unwrap_or(u16::MAX);
    match vt_mermaid::render(source, max_width) {
        Ok(canvas) => drawn(&canvas),
        Err(error) => refused(&error),
    }
    .to_string()
}

fn drawn(canvas: &Canvas<Role>) -> Value {
    let rows: Vec<Vec<Value>> = canvas
        .rows(GlyphSet::Unicode)
        .map(|row| row.into_iter().map(|run| json!({ "text": run.text, "role": role_name(run.role) })).collect())
        .collect();
    json!({ "rows": rows })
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
        _ => "plain",
    }
}

fn error_kind(error: &Error) -> &'static str {
    match error {
        Error::Unsupported { .. } => "unsupported",
        Error::Invalid { .. } => "invalid",
        Error::TooWide { .. } => "too-wide",
        Error::TooLong { .. }
        | Error::TooManyNodes { .. }
        | Error::TooManyEdges { .. }
        | Error::TooManyParticipants { .. }
        | Error::TooManyMessages { .. }
        | Error::TooLarge { .. }
        | Error::TooComplex => "limit",
        Error::Unroutable { .. } => "unroutable",
        _ => "other",
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use vt_mermaid::{MAX_NODES, MAX_SOURCE_BYTES, MAX_WIDTH};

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
    fn runs_side_by_side_in_a_row_have_different_roles() {
        let drawing = rendered("flowchart TD\n  A -->|go| B --> C", 80);

        for row in rows(&drawing) {
            assert!(row.windows(2).all(|pair| pair[0].0 != pair[1].0), "{row:?}");
        }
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
            json!({ "error": "too-wide", "message": "the drawing needs 23 columns, more than the 10 allowed" })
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
    fn an_edge_walled_in_whatever_the_placement_is_unroutable() {
        let source = include_str!("../../benches/inputs/fuzzed-er.mmd");

        assert_eq!(rendered(source, 200)["error"], "unroutable");
    }

    #[test]
    fn a_width_past_what_the_library_takes_draws_as_its_widest() {
        let sideways_chain =
            format!("flowchart LR\n{}", (1..60).map(|index| format!("  n{} --> n{index}\n", index - 1)).collect::<String>());

        assert_eq!(render(&sideways_chain, 70_000), render(&sideways_chain, MAX_WIDTH.into()));
    }
}
