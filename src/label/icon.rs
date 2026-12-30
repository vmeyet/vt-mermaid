//! Font Awesome icons in an HTML label (`fa:fa-car`), and icons named by CSS classes, drawn as a symbol a cell holds.

use std::borrow::Cow;

/// The symbol each icon draws as, by Font Awesome name: one column with no emoji form, which terminals draw one or two
/// columns wide, else an emoji every terminal draws two columns wide. Any other icon is left out.
const SYMBOLS: &[(&str, char)] = &[
    ("arrow-down", '↓'),
    ("arrow-left", '←'),
    ("arrow-right", '→'),
    ("arrow-up", '↑'),
    ("arrows-rotate", '↻'),
    ("ban", '⊘'),
    ("bars", '≡'),
    ("bell", '🔔'),
    ("bolt", '⚡'),
    ("bomb", '💣'),
    ("book", '📖'),
    ("bug", '🐛'),
    ("car", '🚗'),
    ("check", '✓'),
    ("circle", '●'),
    ("circle-info", 'ⓘ'),
    ("close", '✗'),
    ("coffee", '☕'),
    ("exclamation", '!'),
    ("fire", '🔥'),
    ("flag", '⚑'),
    ("globe", '🌐'),
    ("heart", '♡'),
    ("home", '⌂'),
    ("house", '⌂'),
    ("info", 'ⓘ'),
    ("info-circle", 'ⓘ'),
    ("key", '🔑'),
    ("lock", '🔒'),
    ("minus", '−'),
    ("moon", '☾'),
    ("music", '♪'),
    ("pen", '✎'),
    ("pencil", '✎'),
    ("phone", '☏'),
    ("plus", '+'),
    ("question", '?'),
    ("refresh", '↻'),
    ("rocket", '🚀'),
    ("rotate", '↻'),
    ("skull", '💀'),
    ("spinner", '↻'),
    ("square", '■'),
    ("star", '★'),
    ("sun", '☼'),
    ("sync", '↻'),
    ("times", '✗'),
    ("truck", '🚚'),
    ("user", '☻'),
    ("x", '✗'),
    ("xmark", '✗'),
];

/// `text` with each icon mermaid's `/(fa[bklrs]?):fa-([\w-]+)/g` finds drawn as its symbol, whatever its style prefix.
/// An icon without a symbol is left out, as a browser shows mermaid's `<i class="fa fa-…">` without Font Awesome or
/// with a name it does not know.
pub(super) fn drawn(text: &str) -> Cow<'_, str> {
    if !text.contains(":fa-") {
        return Cow::Borrowed(text);
    }
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(at) = rest.find("fa") {
        out.push_str(&rest[..at]);
        rest = &rest[at..];
        if let Some((name, after)) = icon(rest) {
            out.extend(symbol(name));
            rest = after;
        } else {
            out.push_str("fa");
            rest = &rest[2..];
        }
    }
    out.push_str(rest);
    Cow::Owned(out)
}

/// The symbol of the icon CSS `classes` name, as `fa fa-book`, `mdi mdi-star-outline` or `mdi:star`; Material Design Icons
/// share most names with Font Awesome, their `-outline` ones drawn alike.
pub(crate) fn of_classes(classes: &str) -> Option<char> {
    classes.split_whitespace().find_map(|class| {
        let name = class.rsplit(':').next().unwrap_or(class);
        let name = name.strip_prefix("fa-").or_else(|| name.strip_prefix("mdi-")).unwrap_or(name);
        symbol(name.strip_suffix("-outline").unwrap_or(name))
    })
}

/// The name of the icon `text` starts with, and the text after it: `github` for `fab:fa-github`.
fn icon(text: &str) -> Option<(&str, &str)> {
    let after = text.strip_prefix("fa")?;
    let after = after.strip_prefix(['b', 'k', 'l', 'r', 's']).unwrap_or(after);
    let name = after.strip_prefix(":fa-")?;
    let end = name.find(|character: char| !(character.is_ascii_alphanumeric() || matches!(character, '_' | '-'))).unwrap_or(name.len());
    (end > 0).then(|| name.split_at(end))
}

/// The symbol a known icon draws as.
fn symbol(name: &str) -> Option<char> {
    SYMBOLS.iter().find(|&&(known, _)| known == name).map(|&(_, symbol)| symbol)
}

#[cfg(test)]
mod tests {
    use vt_canvas::text_width;

    use super::*;

    #[test]
    fn an_icon_is_drawn_as_its_symbol_with_any_style_prefix() {
        assert_eq!(drawn("fa:fa-check fab:fa-check fak:fa-check fal:fa-check far:fa-check fas:fa-check"), "✓ ✓ ✓ ✓ ✓ ✓");
    }

    #[test]
    fn an_icon_without_a_symbol_is_left_out_and_the_text_around_it_kept() {
        assert_eq!(drawn("Go fab:fa-github now"), "Go  now");
    }

    #[test]
    fn an_icon_next_to_text_ends_at_the_first_character_outside_its_name() {
        assert_eq!(drawn("fa:fa-user's fa:fa-star-and"), "☻'s ");
    }

    #[test]
    fn text_like_an_icon_without_its_name_or_with_another_prefix_is_kept() {
        assert_eq!(drawn("sofa: fa:fa- fax:fa-check FA:fa-check"), "sofa: fa:fa- fax:fa-check FA:fa-check");
    }

    #[test]
    fn css_classes_draw_the_symbol_of_the_icon_they_name() {
        let classes = ["fa fa-book", "fas fa-lg fa-star", "mdi mdi-skull-outline", "mdi:fire", "bomb", "mdi mdi-unknown", ""];

        assert_eq!(classes.map(of_classes), [Some('📖'), Some('★'), Some('💀'), Some('🔥'), Some('💣'), None, None]);
    }

    #[test]
    fn an_icon_name_is_matched_as_written() {
        assert_eq!(drawn("fa:fa-Check"), "");
    }

    #[test]
    fn text_without_an_icon_is_borrowed_as_it_is() {
        assert!(matches!(drawn("sofa fa:"), Cow::Borrowed("sofa fa:")));
    }

    #[test]
    fn every_symbol_takes_one_or_two_columns() {
        assert!(SYMBOLS.iter().all(|&(_, symbol)| matches!(text_width(symbol.encode_utf8(&mut [0; 4])), 1 | 2)));
    }

    #[test]
    fn the_names_are_sorted_and_each_written_once() {
        assert!(SYMBOLS.windows(2).all(|pair| pair[0].0 < pair[1].0));
    }
}
