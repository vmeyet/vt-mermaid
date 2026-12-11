//! The URL a `click` links a node to, kept as mermaid keeps it at its default `strict` security level: through
//! `@braintree/sanitize-url`, which blanks a URL running a script.

use std::sync::Arc;

use super::entity;
use crate::error::{Error, MAX_URL_BYTES};

/// Schemes `sanitize-url` blanks, after any characters but ASCII letters, digits and `_`.
const SCRIPT_SCHEMES: [&str; 3] = ["javascript", "data", "vbscript"];
/// Decoding passes before a URL still encoded is taken for one hiding its scheme: `sanitize-url` decodes until nothing
/// changes, which would take a pass per layer of `%25`.
const DECODING_PASSES: usize = 8;

/// A URL [`kept`] made: at most [`MAX_URL_BYTES`], without control characters, running no script.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Url(Arc<str>);

impl Url {
    pub(crate) fn as_str(&self) -> &str {
        &self.0
    }
}

/// `written` with its entities decoded, as a browser reads the link mermaid writes, without spaces around it nor the
/// characters `sanitize-url` removes, control characters included; or `None` where mermaid draws no link: a blank
/// URL, or one running a script.
/// Refused past [`MAX_URL_BYTES`] as the source writes it, before any work.
pub(crate) fn kept(written: &str) -> Result<Option<Url>, Error> {
    let written = written.trim();
    let bytes = entity::written_bytes(written);
    if bytes > MAX_URL_BYTES {
        return Err(Error::UrlTooLong { bytes });
    }
    let url = without_hidden(&entity::decoded(written));
    let url = url.trim();
    Ok((!url.is_empty() && !runs_script(url)).then(|| Url(Arc::from(url))))
}

/// Whether a browser would run `url` as a script, read as `sanitize-url` reads it: decoded, then its scheme, the text
/// up to a colon, checked unless it starts as a relative URL.
fn runs_script(url: &str) -> bool {
    decoded(url).is_none_or(|decoded| names_script_scheme(&decoded))
}

/// Whether `decoded`, not relative, names one of [`SCRIPT_SCHEMES`] before a colon.
fn names_script_scheme(decoded: &str) -> bool {
    if decoded.starts_with(['.', '/']) || !decoded.contains(':') {
        return false;
    }
    let scheme = decoded.trim_start_matches(|char: char| !(char.is_ascii_alphanumeric() || char == '_'));
    SCRIPT_SCHEMES.iter().any(|script| scheme.starts_with(script))
}

/// `url` in lower case, decoded until nothing changes, or `None` past [`DECODING_PASSES`].
fn decoded(url: &str) -> Option<String> {
    let mut current = url.to_ascii_lowercase();
    for _ in 0..DECODING_PASSES {
        let next = decoded_once(&current);
        if next == current {
            return Some(next);
        }
        current = next;
    }
    None
}

/// One pass of `sanitize-url`'s: percent escapes, numeric entities, `&colon;`, then the entities and escapes standing
/// for spaces and the hidden characters removed.
fn decoded_once(url: &str) -> String {
    let decoded = numeric_entities_decoded(&percent_decoded(url)).replace("&colon;", ":");
    let spaced = ["&newline;", "&tab;", "\\n", "\\r", "\\t"].iter().fold(decoded, |text, escape| text.replace(escape, ""));
    without_hidden(&spaced).to_ascii_lowercase()
}

/// Every `%` and two hex digits as the byte they name.
fn percent_decoded(text: &str) -> String {
    let bytes = text.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut at = 0;
    while let Some(&byte) = bytes.get(at) {
        let hex = bytes.get(at + 1..at + 3).filter(|pair| pair.iter().all(u8::is_ascii_hexdigit));
        match hex.and_then(|pair| u8::from_str_radix(std::str::from_utf8(pair).ok()?, 16).ok()) {
            Some(named) if byte == b'%' => {
                out.push(named);
                at += 3;
            }
            _ => {
                out.push(byte);
                at += 1;
            }
        }
    }
    String::from_utf8_lossy(&out).into_owned()
}

/// Every `&#106;` and `&#x6a;`, its `;` optional, as the character it names.
fn numeric_entities_decoded(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(at) = rest.find("&#") {
        out.push_str(&rest[..at]);
        let after = &rest[at + 2..];
        let (radix, digits) = after.strip_prefix('x').map_or((10, after), |hex| (16, hex));
        let length = digits.find(|char: char| !char.is_digit(radix)).unwrap_or(digits.len());
        if let Some(char) = u32::from_str_radix(&digits[..length], radix).ok().and_then(char::from_u32) {
            out.push(char);
            rest = digits[length..].strip_prefix(';').unwrap_or(&digits[length..]);
        } else {
            out.push_str("&#");
            rest = after;
        }
    }
    out.push_str(rest);
    out
}

fn without_hidden(text: &str) -> String {
    text.chars().filter(|&char| !is_hidden(char)).collect()
}

/// Whether `char` is one `sanitize-url` removes: a control character, which would let a URL end the escape a terminal
/// writes it in, or a zero-width or byte order mark; or a line separator or a mark setting which way text runs, which
/// would let a URL read as another where a terminal shows it.
fn is_hidden(char: char) -> bool {
    char.is_control()
        || matches!(char, '\u{061C}' | '\u{2000}'..='\u{200F}' | '\u{2028}'..='\u{202E}' | '\u{2060}'..='\u{2069}' | '\u{FEFF}')
}

#[cfg(test)]
mod tests {
    use super::*;

    fn kept_url(written: &str) -> Option<String> {
        kept(written).unwrap().map(|url| url.as_str().to_owned())
    }

    #[test]
    fn a_web_address_is_kept_as_written() {
        assert_eq!(kept_url(" https://example.com/a?b=c#d "), Some("https://example.com/a?b=c#d".to_owned()));
    }

    #[test]
    fn relative_mail_and_custom_scheme_urls_are_kept() {
        let urls = ["/docs/page", "./page", "page.html", "mailto:a@example.com", "vscode://file/a.rs"];

        assert!(urls.iter().all(|url| kept_url(url).as_deref() == Some(*url)));
    }

    #[test]
    fn a_url_running_a_script_is_dropped_however_it_is_written() {
        let scripts = [
            "javascript:alert(1)",
            "JavaScript:alert(1)",
            "  \u{1}javascript:alert(1)",
            "java\tscript:alert(1)",
            "java%73cript:alert(1)",
            "java%2573cript:alert(1)",
            "&#106;avascript:alert(1)",
            "&#x6A;avascript:alert(1)",
            "javascript&colon;alert(1)",
            "%20javascript:alert(1)",
            "data:text/html,<script>alert(1)</script>",
            "vbscript:msgbox(1)",
        ];

        assert_eq!(scripts.map(kept_url), [const { None }; 12]);
    }

    #[test]
    fn a_url_naming_a_script_scheme_after_its_own_is_kept() {
        assert_eq!(kept_url("https://example.com/?next=javascript:x"), Some("https://example.com/?next=javascript:x".to_owned()));
    }

    #[test]
    fn a_url_still_encoded_after_every_decoding_pass_is_dropped() {
        let layered = format!("java%{}73cript:alert(1)", "25".repeat(DECODING_PASSES));

        assert_eq!(kept_url(&layered), None);
    }

    #[test]
    fn control_and_zero_width_characters_are_left_out() {
        assert_eq!(kept_url("https://exa\u{1b}]8;;\u{7}mple.com/\u{9c}\u{200b}a\u{feff}"), Some("https://exa]8;;mple.com/a".to_owned()));
    }

    #[test]
    fn line_separators_and_marks_turning_text_right_to_left_are_left_out() {
        let spoofed = "https://example.com/\u{202E}gpj.exe\u{202C}\u{2066}a\u{2069}\u{2028}b\u{2029}\u{200F}\u{61C}";

        assert_eq!(kept_url(spoofed), Some("https://example.com/gpj.exeab".to_owned()));
    }

    #[test]
    fn a_blank_url_is_no_link() {
        assert_eq!([kept_url(""), kept_url("  "), kept_url("\u{7}")], [None, None, None]);
    }

    #[test]
    fn a_url_at_the_length_limit_is_kept() {
        let url = format!("https://{}", "a".repeat(MAX_URL_BYTES - 8));

        assert_eq!(kept_url(&url), Some(url));
    }

    #[test]
    fn a_url_over_the_length_limit_is_refused() {
        let url = format!("https://{}", "a".repeat(MAX_URL_BYTES - 7));

        assert_eq!(kept(&url), Err(Error::UrlTooLong { bytes: MAX_URL_BYTES + 1 }));
    }

    #[test]
    fn a_url_is_held_to_the_length_limit_as_the_source_writes_its_entities() {
        let entities = (MAX_URL_BYTES - 8) / "#35;".len();

        assert_eq!(kept_url(&format!("https://{}", "ﬂ°°35¶ß".repeat(entities))), Some(format!("https://{}", "#".repeat(entities))));
        assert_eq!(kept(&format!("https://{}x", "ﬂ°°35¶ß".repeat(entities))), Err(Error::UrlTooLong { bytes: MAX_URL_BYTES + 1 }));
    }
}
