//! What mermaid does to the text before any diagram's lexer reads it, step for step, each in one pass over the text.

use super::yaml::{self, Value};
use super::{entity, is_space};

/// Characters mermaid puts in place of the `&` an entity such as `#quot;` starts with, and of its `;`.
pub(crate) const ENTITY_START: &str = "ﬂ°";
pub(crate) const ENTITY_END: &str = "¶ß";

/// The text the lexer reads and the settings written beside the diagram.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Prepared {
    pub(crate) text: String,
    /// The front matter's YAML and the directives' JSON, as written: each diagram kind reads the settings it needs.
    pub(crate) config: String,
    /// The front matter's `title`, none when it is empty.
    pub(crate) title: Option<String>,
}

impl Prepared {
    /// The title drawn over the diagram: the one its statements wrote, `written`, else the front matter's, as mermaid hands
    /// its db the front matter's first; none when it shows nothing.
    pub(crate) fn drawn_title(&self, written: Option<&str>) -> Option<String> {
        written.or(self.title.as_deref()).map(entity::decoded).filter(|title| !title.trim().is_empty())
    }
}

/// Line ends unified, quotes in HTML tags made single, the front matter, directives and comment lines left out,
/// entities marked and a newline added.
pub(crate) fn prepare(source: &str) -> Prepared {
    let unified = with_single_quoted_attributes(&source.replace("\r\n", "\n").replace('\r', "\n"));
    let (front_matter, body) = unified.split_at(front_matter_length(&unified).unwrap_or(0));
    let (directives, code) = split_directives(body);
    let code = without_comment_lines(&code);
    let styled = without_last_semicolon(&without_last_semicolon(&code, "style"), "classDef");
    Prepared {
        text: format!("{}\n", with_entities_marked(&styled)),
        config: format!("{front_matter}{directives}"),
        title: title(front_matter),
    }
}

/// Mermaid's `extractFrontMatter`: only the YAML's own `title` counts, never a setting's.
fn title(front_matter: &str) -> Option<String> {
    let lines: Vec<&str> = front_matter.lines().filter(|line| !line.trim_start_matches(is_space).starts_with("---")).collect();
    yaml::top_level(&lines, "title").filter(Value::is_truthy)?.text()
}

/// Mermaid's `matchFrontMatter`: the opening `---`, indented or not, ends at the last line break of the space after
/// it that still leaves a closing fence behind; the body ends at the first closing fence after that.
fn front_matter_length(text: &str) -> Option<usize> {
    let indent_end = text.find(|char: char| !is_space(char) || char == '\n').unwrap_or(text.len());
    let fence_end = indent_end + text[indent_end..].starts_with("---").then_some(3)?;
    let closing_fence = format!("{}---", &text[..indent_end]);
    let closing_end = |at: usize| {
        let after = text[at..].strip_prefix('\n').filter(|rest| rest.starts_with(&closing_fence))?;
        last_line_break(text, text.len() - after.len() + closing_fence.len())
    };
    let opening_ends: Vec<usize> = line_breaks_of_space(text, fence_end).collect();
    let earliest_body = opening_ends.first()? + 1;
    let last_closing = (earliest_body..text.len()).rev().find(|&at| text.is_char_boundary(at) && closing_end(at).is_some())?;
    let opening_end = opening_ends.iter().copied().rfind(|&end| end < last_closing).unwrap_or(opening_ends[0]);
    (opening_end + 1..=last_closing).find_map(|at| if text.is_char_boundary(at) { closing_end(at) } else { None }).map(|end| end + 1)
}

/// Where the line breaks are in the run of spaces starting at `from`.
fn line_breaks_of_space(text: &str, from: usize) -> impl Iterator<Item = usize> + '_ {
    text[from..].char_indices().take_while(|&(_, char)| is_space(char)).filter(|&(_, char)| char == '\n').map(move |(at, _)| from + at)
}

pub(crate) fn last_line_break(text: &str, from: usize) -> Option<usize> {
    line_breaks_of_space(text, from).last()
}

/// Mermaid's `cleanupText`: inside an HTML tag, `="value"` becomes `='value'`.
fn with_single_quoted_attributes(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(open) = rest.find('<') {
        let after = &rest[open + 1..];
        let name = after.find(|char: char| !is_word(char)).unwrap_or(after.len());
        let (before_attributes, attributes) = rest.split_at(open + 1 + name);
        out.push_str(before_attributes);
        rest = attributes;
        if name > 0 {
            let Some(close) = attributes.find('>') else { break };
            out.push_str(&single_quoted(&attributes[..close]));
            rest = &attributes[close..];
        }
    }
    out.push_str(rest);
    out
}

fn single_quoted(attributes: &str) -> String {
    let mut out = String::with_capacity(attributes.len());
    let mut rest = attributes;
    while let Some(at) = rest.find("=\"") {
        let Some(end) = rest[at + 2..].find('"') else { break };
        out.push_str(&rest[..at]);
        out.push_str(&format!("='{}'", &rest[at + 2..at + 2 + end]));
        rest = &rest[at + 2 + end + 1..];
    }
    out.push_str(rest);
    out
}

/// Mermaid's directives, `%%{init: {…}}%%`, as its `directiveRegex` finds them, and the text without them.
fn split_directives(text: &str) -> (String, String) {
    let (mut directives, mut code) = (String::new(), String::with_capacity(text.len()));
    let mut rest = text;
    while let Some(start) = rest.find("%%{") {
        let length = directive_length(&rest[start..]);
        code.push_str(&rest[..start + usize::from(length.is_none())]);
        directives.push_str(&rest[start..start + length.unwrap_or(0)]);
        rest = &rest[start + length.unwrap_or(1)..];
    }
    code.push_str(rest);
    (directives, code)
}

/// `%%{`, a name with or without a `:`, then a word or anything up to `}%%`, then `}%%` if it is there.
fn directive_length(text: &str) -> Option<usize> {
    let name_start = skip_space(text, 3);
    let name_end = name_start + text[name_start..].find(|char: char| !is_word(char)).unwrap_or(text.len() - name_start);
    if name_end == name_start {
        return None;
    }
    let after_colon = skip_space(text, name_end);
    let value_start = skip_space(text, if text[after_colon..].starts_with(':') { after_colon + 1 } else { name_end });
    let value = &text[value_start..];
    let value_end = if value.starts_with(is_word) {
        value_start + value.find(|char: char| !is_word(char)).unwrap_or(value.len())
    } else {
        let ends = |(at, char)| matches!(char, '\u{2028}' | '\u{2029}') || value[at..].starts_with("}%%");
        value_start + value.char_indices().find(|&start| ends(start)).map_or(value.len(), |(at, _)| at)
    };
    let end = skip_space(text, value_end);
    Some(if text[end..].starts_with("}%%") { end + 3 } else { end })
}

/// Mermaid's `cleanupComments`: a line holding only a `%%` comment goes with the blank lines before it, then the
/// spaces the text starts with.
fn without_comment_lines(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut copied = 0;
    let mut line = 0;
    while line < text.len() {
        let marker = skip_space(text, line);
        let comment = text[marker..].strip_prefix("%%").filter(|rest| rest.starts_with(|char| char != '{' && char != '\n'));
        if let Some(rest) = comment {
            let end = text.len() - rest.len() + rest.find('\n').map_or(rest.len(), |at| at + 1);
            out.push_str(&text[copied..line]);
            (copied, line) = (end, end);
        } else {
            let Some(next) = text[marker..].find('\n') else { break };
            line = marker + next + 1;
        }
    }
    out.push_str(&text[copied..]);
    out.trim_start_matches(is_space).to_owned()
}

/// Mermaid's `encodeEntities` first step: on a line with `keyword`, then `:`, `#` in the same word, then a `;`, the
/// last `;` goes.
fn without_last_semicolon(text: &str, keyword: &str) -> String {
    if !text.contains(keyword) {
        return text.to_owned();
    }
    let lines = text.split_inclusive(['\n', '\u{2028}', '\u{2029}']);
    lines
        .map(|line| match line.find(keyword).zip(line.rfind(';')) {
            Some((start, end)) if start + keyword.len() <= end && colon_then_hash(&line[start + keyword.len()..end]) => {
                format!("{}{}", &line[..end], &line[end + 1..])
            }
            _ => line.to_owned(),
        })
        .collect()
}

fn colon_then_hash(text: &str) -> bool {
    let mut colon = false;
    text.chars().any(|char| {
        colon = match char {
            ':' => true,
            _ if is_space(char) => false,
            _ => colon,
        };
        char == '#' && colon
    })
}

/// Mermaid's `encodeEntities`: `#quot;` becomes `ﬂ°quot¶ß`, `#35;` becomes `ﬂ°°35¶ß`.
fn with_entities_marked(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(hash) = rest.find('#') {
        let name = &rest[hash + 1..];
        let length = name.find(|char: char| !is_word(char)).unwrap_or(name.len());
        out.push_str(&rest[..hash]);
        if length > 0 && name[length..].starts_with(';') {
            let numeric = name[..length].bytes().all(|byte| byte.is_ascii_digit());
            out.push_str(&format!("{ENTITY_START}{}{}{ENTITY_END}", if numeric { "°" } else { "" }, &name[..length]));
            rest = &name[length + 1..];
        } else {
            out.push('#');
            rest = name;
        }
    }
    out.push_str(rest);
    out
}

/// Mermaid's `stripAnyComments`, which its diagram detection runs: each `%%` up to its line end, with the spaces
/// before it, becomes a line end; a `%%` on the last line, without a line end, stays.
pub(crate) fn without_any_comments(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut consumed = 0;
    while let Some(marker) = text[consumed..].find("%%").map(|at| consumed + at) {
        let Some(line_end) = text[marker..].find('\n').map(|at| marker + at) else { break };
        let start = consumed + text[consumed..marker].trim_end_matches(is_space).len();
        out.push_str(&text[consumed..start]);
        out.push('\n');
        consumed = line_end + 1;
    }
    out.push_str(&text[consumed..]);
    out
}

fn skip_space(text: &str, from: usize) -> usize {
    from + text[from..].find(|char| !is_space(char)).unwrap_or(text.len() - from)
}

/// A character of a JavaScript regex `\w`.
pub(crate) fn is_word(char: char) -> bool {
    char.is_ascii_alphanumeric() || char == '_'
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_tag_never_closed_and_those_after_it_keep_their_attributes_as_written() {
        assert_eq!(prepare("<b class=\"x\"> <<b class=\"y\" <c d=\"z\"").text, "<b class='x'> <<b class=\"y\" <c d=\"z\"\n");
    }

    #[test]
    fn a_directive_ends_at_its_closing_mark_or_a_line_separator_whichever_comes_first() {
        assert_eq!(split_directives("%%{a:\"x}%%b\u{2028}c"), ("%%{a:\"x}%%".to_owned(), "b\u{2028}c".to_owned()));
        assert_eq!(split_directives("%%{a:\"x\u{2028}b}%%c"), ("%%{a:\"x\u{2028}".to_owned(), "b}%%c".to_owned()));
    }

    #[test]
    fn line_ends_are_unified_and_a_newline_is_added() {
        assert_eq!(prepare("graph TD\r\nA\rB").text, "graph TD\nA\nB\n");
    }

    #[test]
    fn the_front_matter_and_directives_are_kept_as_settings() {
        let prepared = prepare("---\ntitle: a\n---\n%%{init: {}}%%\ngraph TD");

        assert_eq!(prepared.config, "---\ntitle: a\n---\n%%{init: {}}%%");
    }

    #[test]
    fn the_title_is_the_front_matter_s_own_and_none_when_empty() {
        let title = |source: &str| prepare(source).title;

        assert_eq!(
            title("---\ntitle: My, diagram\nconfig:\n  title: b\n---\n%%{init: {\"title\": \"c\"}}%%\npie"),
            Some("My, diagram".to_owned())
        );
        assert_eq!(title("  ---\n  title: a\n  ---\n  pie"), Some("a".to_owned()));
        assert_eq!(title("---\ntitle: ''\n---\npie"), None);
        assert_eq!(title("pie title a"), None);
    }

    #[test]
    fn double_quotes_inside_a_tag_become_single() {
        assert_eq!(with_single_quoted_attributes(r#"A["<b class="x" id="y">t</b>"] "q""#), r#"A["<b class='x' id='y'>t</b>"] "q""#);
        assert_eq!(with_single_quoted_attributes(r#"a < b="c""#), r#"a < b="c""#);
    }

    #[test]
    fn the_title_a_statement_writes_is_drawn_else_the_front_matter_s_and_an_empty_one_hides_it() {
        let drawn = |written| prepare("---\ntitle: Matter\n---\ngantt").drawn_title(written);

        assert_eq!(drawn(None), Some("Matter".to_owned()));
        assert_eq!(drawn(Some("Tom ﬂ°amp¶ß Ann")), Some("Tom & Ann".to_owned()));
        assert_eq!(drawn(Some(" ")), None);
        assert_eq!(prepare("gantt").drawn_title(None), None);
    }

    #[test]
    fn the_front_matter_is_left_out() {
        assert_eq!(prepare("---\ntitle: a\n---\ngraph TD").text, "graph TD\n");
        assert_eq!(prepare("  ---\n  title: a\n  ---\n\ngraph TD").text, "graph TD\n");
        assert_eq!(front_matter_length("---\ntitle: a\ngraph TD"), None);
    }

    #[test]
    fn the_longest_opening_that_leaves_a_closing_fence_is_taken() {
        assert_eq!(prepare("---\n\n---\n\nMORE\n---\nrest").text, "rest\n");
    }

    #[test]
    fn directives_are_left_out_up_to_their_closing_marks() {
        assert_eq!(split_directives("%%{init: {\"theme\": \"dark\"}}%%\ngraph TD").1, "\ngraph TD");
        assert_eq!(split_directives("%%{wrap}%%graph"), ("%%{wrap}%%".to_owned(), "graph".to_owned()));
        assert_eq!(split_directives("%%{ }%% x").1, "%%{ }%% x");
    }

    #[test]
    fn a_word_after_the_name_ends_a_directive() {
        assert_eq!(split_directives("%%{init: abc def}%%").1, "def}%%");
    }

    #[test]
    fn comment_lines_go_with_the_blank_lines_before_them() {
        assert_eq!(without_comment_lines("%% one\ngraph TD\n\n  %% two\nA %% three\n%%\n"), "graph TD\nA %% three\n%%\n");
    }

    #[test]
    fn the_last_semicolon_of_a_style_line_with_a_colour_goes() {
        assert_eq!(without_last_semicolon("style A fill:#f9f;stroke:#333;\nB;", "style"), "style A fill:#f9f;stroke:#333\nB;");
        assert_eq!(without_last_semicolon("style A fill: #f9f;", "style"), "style A fill: #f9f;");
    }

    #[test]
    fn any_comment_becomes_a_line_end_with_the_spaces_before_it() {
        assert_eq!(without_any_comments("%%\nsequenceDiagram\n  A %% c\nB %%"), "\nsequenceDiagram\n  A\nB %%");
    }

    #[test]
    fn entities_are_marked_as_mermaid_marks_them() {
        assert_eq!(with_entities_marked("a #quot; b #35; #x #;"), "a ﬂ°quot¶ß b ﬂ°°35¶ß #x #;");
    }
}
