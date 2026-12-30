//! The title a drawing must show over the diagram: the front matter's.

use crate::expected::Kind;

impl Kind {
    /// Whether mermaid draws the front matter's title over this kind.
    fn titled(self) -> bool {
        !matches!(self, Self::Block | Self::Architecture)
    }
}

/// The front matter's title of `source`, its top-level key, none when `kind` draws none or a `title` statement is drawn instead. Only a value
/// on the line of its key is read, which every titled diagram with a node has.
pub(crate) fn expected(source: &str, kind: Kind) -> Option<String> {
    let (front_matter, body) = source.trim_start().strip_prefix("---")?.split_once("\n---")?;
    let written = body.lines().any(|line| line.trim_start().starts_with("title"));
    let first = front_matter.lines().find(|line| !line.trim().is_empty())?;
    let indent = &first[..first.len() - first.trim_start().len()];
    let value = front_matter.lines().find_map(|line| line.strip_prefix(indent)?.strip_prefix("title:"))?.trim();
    let title = serde_json::from_str(value).unwrap_or_else(|_unquoted| value.to_owned());
    (kind.titled() && !written && !title.is_empty()).then_some(title)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_front_matter_s_title_is_expected_with_its_quotes_gone() {
        let title = |value: &str| expected(&format!("---\ntitle: {value}\nconfig: {{}}\n---\nflowchart TD\n  a"), Kind::Flowchart);

        assert_eq!(title("My \"plan\""), Some("My \"plan\"".to_owned()));
        assert_eq!(title(r#""Set {\"wrap\":true}""#), Some("Set {\"wrap\":true}".to_owned()));
        assert_eq!(expected("flowchart TD\n  title: a", Kind::Flowchart), None);
        assert_eq!(expected("---\ndescription: >-\n  title: a\n---\ngitGraph\n  commit", Kind::Git), None);
    }

    #[test]
    fn no_title_is_expected_of_a_kind_drawn_without_or_under_a_title_statement() {
        assert_eq!(expected("---\ntitle: a\n---\nblock\n  b", Kind::Block), None);
        assert_eq!(expected("---\ntitle: a\n---\ngantt\n  title b\n  c : 1d", Kind::Gantt), None);
    }
}
