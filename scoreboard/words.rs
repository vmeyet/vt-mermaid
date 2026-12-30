//! The words a label shows, read the same from the oracle and from every tool's drawing.

const BREAKS: [&str; 3] = ["<br>", "<br/>", "<br />"];

/// The words a label shows once its markup is gone, the oracle's escaped characters read back; a Font Awesome icon
/// (`fa:fa-car`) is no word, as mermaid draws an icon there.
pub(crate) fn words(label: &str) -> Vec<String> {
    let text = without_markup(label);
    let text = text.replace("&amp;", "&").replace("&lt;", "<").replace("&gt;", ">").replace("&quot;", "\"").replace("&#39;", "'");
    text.split_whitespace().filter(|word| !is_icon(word)).map(str::to_owned).collect()
}

/// The words of each of `labels` that shows any.
pub(crate) fn labels(labels: impl IntoIterator<Item = impl AsRef<str>>) -> Vec<Vec<String>> {
    labels.into_iter().map(|label| words(label.as_ref())).filter(|words| !words.is_empty()).collect()
}

fn is_icon(word: &str) -> bool {
    let prefix = word.strip_prefix("fa").map(|rest| rest.strip_prefix(['b', 'k', 'l', 'r', 's']).unwrap_or(rest));
    prefix.and_then(|rest| rest.strip_prefix(":fa-")).is_some_and(|name| !name.is_empty())
}

/// Text with its markup gone, the same for the oracle's labels and every tool's drawing: `<br>` in any spelling
/// becomes a space, tags go, and so do markdown emphasis and backticks.
pub(crate) fn without_markup(text: &str) -> String {
    let text = BREAKS.iter().fold(text.to_owned(), |text, line_break| text.replace(line_break, " "));
    without_tags(&text).replace(['`', '*', '_'], "")
}

/// A `<` that opens no tag, as in `2 < 4`, is text.
fn without_tags(text: &str) -> String {
    let mut kept = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(start) = rest.find('<') {
        let (before, from) = rest.split_at(start);
        kept.push_str(before);
        let skipped = tag_length(from).unwrap_or_else(|| {
            kept.push('<');
            1
        });
        rest = &from[skipped..];
    }
    kept.push_str(rest);
    kept
}

/// The length of the tag `text` starts with: `<`, a letter or `/`, then up to the next `>` on the line.
fn tag_length(text: &str) -> Option<usize> {
    let opens = text[1..].starts_with(|char: char| char.is_ascii_alphabetic() || char == '/');
    let end = 1 + text[1..].find(['>', '<', '\n'])?;
    (opens && text[end..].starts_with('>')).then_some(end + 1)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_label_loses_its_markup_and_keeps_its_words() {
        assert_eq!(words("`The **cat**`<br>in &amp; <strong>out</strong>"), ["The", "cat", "in", "&", "out"]);
    }

    #[test]
    fn underscores_go_as_markdown_emphasis_does() {
        assert_eq!(words("_a_ __b__ snake_case"), ["a", "b", "snakecase"]);
    }

    #[test]
    fn a_font_awesome_icon_is_no_word() {
        assert_eq!(words("fa:fa-car Car fab:fa-github"), ["Car"]);
    }

    #[test]
    fn every_spelling_of_a_line_break_is_a_space_and_a_tag_goes() {
        assert_eq!(without_markup("a<br>b<br/>c<br />d <b>bold</b>er"), "a b c d bolder");
    }

    #[test]
    fn an_angle_bracket_opening_no_tag_is_text() {
        assert_eq!(without_markup("5 > 3 && 2 < 4"), "5 > 3 && 2 < 4");
    }
}
