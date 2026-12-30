//! Entities in labels: mermaid's own (`#quot;`, `#35;`, marked by [`prepare`](super::prepare())) and HTML's (`&amp;`),
//! both shown as the character they name, as a browser shows mermaid's labels.

use super::prepare::{ENTITY_END, ENTITY_START};

/// The entities a label most likely holds; any other is shown as written.
const NAMED: [(&str, char); 36] = [
    ("amp", '&'),
    ("lt", '<'),
    ("gt", '>'),
    ("quot", '"'),
    ("apos", '\''),
    ("nbsp", '\u{a0}'),
    ("equals", '='),
    ("copy", '©'),
    ("reg", '®'),
    ("trade", '™'),
    ("hellip", '…'),
    ("mdash", '—'),
    ("ndash", '–'),
    ("lsquo", '‘'),
    ("rsquo", '’'),
    ("ldquo", '“'),
    ("rdquo", '”'),
    ("laquo", '«'),
    ("raquo", '»'),
    ("bull", '•'),
    ("middot", '·'),
    ("deg", '°'),
    ("plusmn", '±'),
    ("times", '×'),
    ("divide", '÷'),
    ("ge", '≥'),
    ("le", '≤'),
    ("ne", '≠'),
    ("infin", '∞'),
    ("larr", '←'),
    ("rarr", '→'),
    ("uarr", '↑'),
    ("darr", '↓'),
    ("harr", '↔'),
    ("lArr", '⇐'),
    ("rArr", '⇒'),
];

/// `text` with mermaid's marks turned back into entities, then every entity it knows decoded.
pub(crate) fn decoded(text: &str) -> String {
    let entities = text.replace(&format!("{ENTITY_START}°"), "&#").replace(ENTITY_START, "&").replace(ENTITY_END, ";");
    let mut out = String::with_capacity(entities.len());
    let mut rest = entities.as_str();
    while let Some(start) = rest.find('&') {
        out.push_str(&rest[..start]);
        let after = &rest[start + 1..];
        if let Some((char, following)) = entity(after) {
            out.push(char);
            rest = following;
        } else {
            out.push('&');
            rest = after;
        }
    }
    out.push_str(rest);
    out
}

/// The character of the entity whose `&` stands right before `text`, and the text after its `;`. No entity holds another
/// `&`, so none is looked for past the next one.
fn entity(text: &str) -> Option<(char, &str)> {
    let end = text.find([';', '&'])?;
    let following = text[end..].strip_prefix(';')?;
    Some((character(&text[..end])?, following))
}

/// Bytes of `text` with mermaid's marks turned back into the entities as the source writes them: `ﬂ°°35¶ß` counts
/// the 4 bytes of `#35;`.
pub(crate) fn written_bytes(text: &str) -> usize {
    let saved = |mark: &str, written: &str| text.matches(mark).count() * (mark.len() - written.len());
    text.len() - saved(ENTITY_START, "#") - saved(&format!("{ENTITY_START}°"), ENTITY_START) - saved(ENTITY_END, ";")
}

/// The character `&name;` names: a known name, `#` and a decimal code, `#x` and a hexadecimal one.
fn character(name: &str) -> Option<char> {
    let code = match name.strip_prefix('#') {
        Some(hex) if hex.starts_with(['x', 'X']) => u32::from_str_radix(&hex[1..], 16).ok(),
        Some(decimal) => decimal.parse().ok(),
        None => return NAMED.iter().find(|(known, _)| *known == name).map(|&(_, char)| char),
    };
    code.and_then(char::from_u32).filter(|&char| char != '\0')
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mermaid_entities_and_html_ones_become_their_characters() {
        assert_eq!(decoded("ﬂ°quot¶ßhiﬂ°quot¶ß ﬂ°°35¶ß &amp; &#x2192; &ge;"), "\"hi\" # & → ≥");
    }

    #[test]
    fn an_unknown_or_unclosed_entity_is_shown_as_written() {
        assert_eq!(decoded("ﬂ°nope¶ß &copy &#xZZ; a & b"), "&nope; &copy &#xZZ; a & b");
    }

    #[test]
    fn a_numeric_entity_takes_any_number_of_leading_zeros() {
        assert_eq!(decoded(&format!("&#{}65;", "0".repeat(1_000))), "A");
    }

    #[test]
    fn an_ampersand_before_an_entity_is_shown_as_written() {
        assert_eq!(decoded("&&amp; &#&#65; &a&lt;"), "&& &#A &a<");
    }

    #[test]
    fn marked_entities_count_the_bytes_the_source_writes_them_in() {
        assert_eq!(written_bytes("aﬂ°quot¶ß ﬂ°°35¶ß &amp;"), "a#quot; #35; &amp;".len());
    }
}
