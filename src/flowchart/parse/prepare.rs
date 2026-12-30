//! What mermaid's flowchart parser adds to the preparation every diagram kind shares.

use crate::source::{self, last_line_break, yaml};

/// The text the flowchart lexer reads and what the configuration changes in its meaning.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Prepared {
    pub(super) text: String,
    pub(super) config: Config,
}

/// The settings of a front matter or a directive that change what a flowchart means.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(super) struct Config {
    /// `inheritDir`: a subgraph without its own direction takes the flowchart's.
    pub(super) inherits_direction: bool,
    /// `layout: grid`: each node's `row` and `column` must be whole numbers.
    pub(super) on_grid: bool,
}

/// The shared preparation, then the spaces after a closing brace cut to one line end.
pub(super) fn prepare(prepared: &source::Prepared) -> Prepared {
    Prepared { text: with_braces_ending_lines(&prepared.text), config: config(&prepared.config) }
}

/// The settings a front matter's YAML or a directive's JSON writes that change what a flowchart means.
fn config(written: &str) -> Config {
    Config {
        inherits_direction: yaml::setting(written, "inheritDir") == Some(yaml::Value::Bool(true)),
        on_grid: yaml::setting(written, "layout") == Some(yaml::Value::Text("grid".to_owned())),
    }
}

/// Mermaid's flowchart parser cuts the spaces after a `}` up to the last line end among them to that line end.
fn with_braces_ending_lines(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(brace) = rest.find('}') {
        out.push_str(&rest[..=brace]);
        rest = &rest[brace + 1..];
        if let Some(line_end) = last_line_break(rest, 0) {
            out.push('\n');
            rest = &rest[line_end + 1..];
        }
    }
    out.push_str(rest);
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn inherit_dir_is_read_from_the_front_matter_or_a_directive() {
        let inherits = |source: &str| prepare(&source::prepare(source)).config.inherits_direction;

        assert!(inherits("---\nconfig:\n  flowchart:\n    inheritDir: true\n---\ngraph TD"));
        assert!(inherits("%%{init: {\"flowchart\": { \"inheritDir\": true }}}%%\ngraph TD"));
        assert!(!inherits("graph TD\n  A[inheritDir: true]"));
    }

    #[test]
    fn spaces_after_a_brace_end_at_their_last_line_end() {
        assert_eq!(with_braces_ending_lines("}  \n \n  A} B\n"), "}\n  A} B\n");
    }
}
