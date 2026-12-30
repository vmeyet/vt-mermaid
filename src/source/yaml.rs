//! An `@{ … }` block, a flowchart node's or a sequence participant's: the YAML mermaid reads it as, flat `key: value`
//! pairs, inline or one per line; and a setting the front matter or a directive writes.

use std::collections::HashSet;
use std::mem;

use super::is_space;

/// A block YAML refuses.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Malformed;

/// How a block's pairs are written: inline between braces, where `,` and brackets end a plain value, or one per line.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Mapping {
    Flow,
    Block,
}

/// A value as YAML's JSON schema resolves it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Value {
    Text(String),
    Number(String),
    Bool(bool),
    Null,
    /// A nested mapping or sequence, which no key mermaid reads holds.
    Nested,
}

impl Value {
    /// JavaScript's truthiness, which decides whether mermaid uses a key.
    pub(crate) fn is_truthy(&self) -> bool {
        match self {
            Self::Text(text) => !text.is_empty(),
            Self::Number(number) => number.parse::<f64>().is_ok_and(|number| number != 0.0),
            Self::Bool(value) => *value,
            Self::Null => false,
            Self::Nested => true,
        }
    }

    /// The value as a label shows it.
    pub(crate) fn text(&self) -> Option<String> {
        match self {
            Self::Text(text) | Self::Number(text) => Some(text.clone()),
            Self::Bool(value) => Some(value.to_string()),
            Self::Null | Self::Nested => None,
        }
    }
}

/// A block's keys and values, in order, each key once.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Block {
    pairs: Vec<(String, Value)>,
}

impl Block {
    /// The value of `key` when JavaScript counts it as given, as mermaid's `if (doc.key)` does.
    pub(crate) fn given(&self, key: &str) -> Option<&Value> {
        self.value(key).filter(|value| value.is_truthy())
    }

    /// The value of `key` unless it is missing or null, as JavaScript's `doc.key ?? fallback` takes it.
    pub(crate) fn value(&self, key: &str) -> Option<&Value> {
        self.written(key).filter(|value| **value != Value::Null)
    }

    /// The value of `key`, null or not.
    pub(crate) fn written(&self, key: &str) -> Option<&Value> {
        self.pairs.iter().find(|(name, _)| name == key).map(|(_, value)| value)
    }
}

/// The pairs of a block, as mermaid hands it to YAML: one line is a flow mapping, several a block mapping.
pub(crate) fn read(block: &str) -> Result<Block, Malformed> {
    let pairs = if block.contains('\n') { block_pairs(block)? } else { flow_pairs(block)? };
    let distinct: HashSet<&str> = pairs.iter().map(|(key, _)| key.as_str()).collect();
    let duplicate = distinct.len() < pairs.len();
    if duplicate { Err(Malformed) } else { Ok(Block { pairs }) }
}

/// The scalar the last `key: value` of a front matter's YAML or a directive's JSON gives `key`.
pub(crate) fn setting(config: &str, key: &str) -> Option<Value> {
    scalars(config, key).next()
}

/// Every scalar `config` gives `key`, the last first: the key quoted or not, first on its line, after `{` or `,`, or
/// opening a list's item, so a text mentioning it is not read.
pub(crate) fn scalars(config: &str, key: &str) -> impl Iterator<Item = Value> {
    config.rmatch_indices(key).filter_map(move |(at, _)| {
        let after = after_key(config, at, key)?.trim_start_matches(is_space);
        if after.starts_with(['"', '\'']) {
            let (value, rest) = scalar(after, Mapping::Flow).ok()?;
            return (!after[..after.len() - rest.len()].contains('\n')).then_some(value);
        }
        if after.starts_with(['{', '[']) {
            return None;
        }
        let written = after.split(['\n', ',', '{', '}', '[', ']']).next()?;
        let plain = without_comment(written).trim_end_matches(is_space);
        let opens_mapping = plain_end(plain, Mapping::Flow) < plain.len();
        (!opens_mapping).then(|| resolved(plain))
    })
}

/// The text of each mapping `config` gives `key`, one inside another left in it: between its braces, or the lines
/// deeper than the key's.
pub(crate) fn mappings<'a>(config: &'a str, key: &str) -> Vec<&'a str> {
    let mut found = Vec::new();
    let mut resume_at = 0;
    while let Some(at) = config[resume_at..].find(key).map(|at| resume_at + at) {
        resume_at = at + key.len();
        if let Some(after) = after_key(config, at, key) {
            let text = mapping_text(after, || depth_of(&config[config[..at].rfind('\n').map_or(0, |end| end + 1)..]));
            resume_at = config.len() - after.len() + text.len();
            found.push(text);
        }
    }
    found
}

/// The mapping `after` opens with, what follows its key's `:`: in braces, else its lines deeper than the `depth` of the key's.
/// The depth is worked out only then, as one line can hold thousands of mappings in braces.
fn mapping_text(after: &str, depth: impl Fn() -> usize) -> &str {
    if after.trim_start_matches(is_space).starts_with('{') {
        let rest = nested(after, '{').unwrap_or_default();
        return &after[..after.len() - rest.len()];
    }
    let (first, rest) = after.split_at(after.find('\n').map_or(after.len(), |end| end + 1));
    let depth = depth();
    let under: usize = rest.split_inclusive('\n').take_while(|line| is_under(line, depth)).map(str::len).sum();
    &after[..first.len() + under]
}

/// The text after the `:` of the `key` written at `at`, none when what is there is no key.
fn after_key<'a>(config: &'a str, at: usize, key: &str) -> Option<&'a str> {
    let after = &config[at + key.len()..];
    let after = after.strip_prefix(['"', '\'']).unwrap_or(after).trim_start_matches(is_space).strip_prefix(':')?;
    opens_key(&config[..at]).then_some(after)
}

/// Whether a key may start after `before`: on a new line, after `{` or `,`, or after a list's `- `, quoted or not.
fn opens_key(before: &str) -> bool {
    let unquoted = before.strip_suffix(['"', '\'']).unwrap_or(before);
    let opening = without_blanks(unquoted);
    let has_blank_after = opening.len() < unquoted.len();
    let opening = match opening.strip_suffix('-') {
        Some(item) if has_blank_after => without_blanks(item),
        _ => opening,
    };
    opening.is_empty() || opening.ends_with(['\n', '{', ','])
}

/// `text` without the blanks ending its last line.
fn without_blanks(text: &str) -> &str {
    text.trim_end_matches(|char| is_space(char) && char != '\n')
}

/// The value the block mapping of a front matter's `lines` gives `key` itself, not one nested deeper.
pub(crate) fn top_level(lines: &[&str], key: &str) -> Option<Value> {
    let is_blank = |line: &str| line.trim_matches(is_space).is_empty();
    let depth = lines.iter().find(|line| !is_blank(line)).map(|line| depth_of(line))?;
    let names_key = |line: &str| {
        let name = line.trim_start_matches(is_space).trim_start_matches(['"', '\'']);
        name.strip_prefix(key).is_some_and(|after| after.trim_start_matches(['"', '\'']).trim_start_matches(is_space).starts_with(':'))
    };
    let start = lines.iter().position(|line| depth_of(line) == depth && names_key(line))?;
    let deeper = lines[start + 1..].iter().take_while(|line| is_under(line, depth)).count();
    let (_, value) = block_pairs(&lines[start..=start + deeper].join("\n")).ok()?.pop()?;
    Some(value)
}

/// `{ key: value, key: "value" }`.
fn flow_pairs(block: &str) -> Result<Vec<(String, Value)>, Malformed> {
    let mut pairs = Vec::new();
    let mut rest = without_comment(block).trim_matches(is_space);
    while !rest.is_empty() {
        let (key, after_key) = scalar(rest, Mapping::Flow)?;
        let after_colon = after_key.trim_start_matches(is_space).strip_prefix(':');
        let (value, after_value) = match after_colon {
            Some(after) => value(after.trim_start_matches(is_space), Mapping::Flow)?,
            None => (Value::Null, after_key),
        };
        pairs.push((key.text().unwrap_or_default(), value));
        let after_value = after_value.trim_start_matches(is_space);
        rest = match after_value.strip_prefix(',') {
            Some(after) => after.trim_start_matches(is_space),
            None if after_value.is_empty() => after_value,
            None => return Err(Malformed),
        };
    }
    Ok(pairs)
}

/// One `key: value` per line, a more indented line without a key going on with the value before.
fn block_pairs(block: &str) -> Result<Vec<(String, Value)>, Malformed> {
    let mut pairs: Vec<(String, Value)> = Vec::new();
    let mut indent = None;
    let mut lines = block.lines().peekable();
    while let Some(line) = lines.next() {
        let content = without_comment(line).trim_end_matches(is_space);
        let depth = content.len() - content.trim_start_matches(is_space).len();
        let content = &content[depth..];
        if content.is_empty() {
            continue;
        }
        let deeper = indent.is_some_and(|indent| depth > indent);
        if let Some((_, Value::Text(scalar))) =
            pairs.last_mut().filter(|(_, value)| deeper && matches!(value, Value::Text(text) if is_block_scalar(text)))
        {
            let indicator = mem::take(scalar);
            let mut body = vec![line];
            while let Some(next) = lines.next_if(|next| is_under(next, indent.unwrap_or(0))) {
                body.push(next);
            }
            *scalar = block_scalar(&indicator, &body);
            continue;
        }
        if let (true, Some((_, Value::Text(text)))) = (deeper, pairs.last_mut()) {
            text.push(' ');
            text.push_str(content);
            continue;
        }
        if let (true, Some((_, value @ Value::Null))) = (deeper, pairs.last_mut()) {
            *value = if opens_nested(content) {
                while lines.next_if(|next| is_under(next, indent.unwrap_or(0))).is_some() {}
                Value::Nested
            } else {
                whole_value(content)?
            };
            continue;
        }
        if indent.is_some_and(|indent| depth != indent) {
            return Err(Malformed);
        }
        indent = Some(depth);
        let (key, after_key) = scalar(content, Mapping::Block)?;
        let after_colon = after_key.trim_start_matches(is_space).strip_prefix(':').ok_or(Malformed)?;
        pairs.push((key.text().unwrap_or_default(), whole_value(after_colon.trim_start_matches(is_space))?));
    }
    Ok(pairs)
}

/// The value `text` holds from end to end, in a block mapping.
fn whole_value(text: &str) -> Result<Value, Malformed> {
    let (value, rest) = value(text, Mapping::Block)?;
    if rest.trim_matches(is_space).is_empty() { Ok(value) } else { Err(Malformed) }
}

/// Whether `line` belongs to what a line indented by `depth` opens: it is blank or deeper.
fn is_under(line: &str, depth: usize) -> bool {
    line.trim_matches(is_space).is_empty() || depth_of(line) > depth
}

/// Whether a line under a key opens a mapping or a list rather than going on with a text.
fn opens_nested(line: &str) -> bool {
    line == "-"
        || line.starts_with("- ")
        || scalar(line, Mapping::Block).is_ok_and(|(_, rest)| rest.trim_start_matches(is_space).starts_with(':'))
}

/// `|` or `>`, with a chomping indicator: the lines after the key are the value.
fn is_block_scalar(text: &str) -> bool {
    matches!(text, "|" | "|-" | "|+" | ">" | ">-" | ">+")
}

fn depth_of(line: &str) -> usize {
    line.len() - line.trim_start_matches(is_space).len()
}

/// A literal (`|`) block keeps its line ends, a folded one (`>`) joins its lines with spaces; both end with one line
/// end, none with `-`, all of them with `+`.
fn block_scalar(indicator: &str, lines: &[&str]) -> String {
    let indent = lines.iter().filter(|line| !line.trim_matches(is_space).is_empty()).map(|line| depth_of(line)).min().unwrap_or(0);
    let lines: Vec<&str> = lines.iter().map(|line| line.get(indent..).unwrap_or("")).collect();
    let content_end = lines.iter().rposition(|line| !line.is_empty()).map_or(0, |last| last + 1);
    let separator = if indicator.starts_with('|') { "\n" } else { " " };
    let joined = lines[..content_end].join(separator);
    match indicator.chars().nth(1) {
        Some('-') => joined,
        Some('+') => format!("{joined}{}", "\n".repeat(lines.len() - content_end + 1)),
        _ => format!("{joined}\n"),
    }
}

/// The line before a `#` that starts a comment: at its start or after a space, outside quotes.
fn without_comment(line: &str) -> &str {
    let mut quote = None;
    let mut previous = ' ';
    for (at, char) in line.char_indices() {
        match (quote, char) {
            (None, '"' | '\'') => quote = Some(char),
            (Some(open), _) if char == open => quote = None,
            (None, '#') if is_space(previous) => return &line[..at],
            _ => {}
        }
        previous = char;
    }
    line
}

fn value(text: &str, mapping: Mapping) -> Result<(Value, &str), Malformed> {
    if let Some(open) = text.chars().next().filter(|char| matches!(char, '{' | '[')) {
        return nested(text, open).map(|rest| (Value::Nested, rest));
    }
    scalar(text, mapping)
}

/// A quoted or plain scalar and the text after it; a plain one ends at `: `, and in a flow mapping at `,` or `}`.
fn scalar(text: &str, mapping: Mapping) -> Result<(Value, &str), Malformed> {
    match text.chars().next() {
        Some('"') => double_quoted(&text[1..]).map(|(inside, rest)| (Value::Text(inside), rest)),
        Some('\'') => single_quoted(&text[1..]).map(|(inside, rest)| (Value::Text(inside), rest)),
        _ => {
            let end = plain_end(text, mapping);
            Ok((resolved(text[..end].trim_end_matches(is_space)), &text[end..]))
        }
    }
}

fn plain_end(text: &str, mapping: Mapping) -> usize {
    let flow = mapping == Mapping::Flow;
    let mut chars = text.char_indices().peekable();
    while let Some((at, char)) = chars.next() {
        let next = chars.peek().map(|&(_, next)| next);
        let ends_key = char == ':' && next.is_none_or(|next| is_space(next) || (flow && matches!(next, ',' | '}' | ']')));
        if ends_key || (flow && matches!(char, ',' | '{' | '}' | '[' | ']')) {
            return at;
        }
    }
    text.len()
}

fn resolved(plain: &str) -> Value {
    match plain {
        "" | "~" | "null" | "Null" | "NULL" => Value::Null,
        "true" | "True" | "TRUE" => Value::Bool(true),
        "false" | "False" | "FALSE" => Value::Bool(false),
        _ if is_number(plain) => Value::Number(plain.to_owned()),
        _ => Value::Text(plain.to_owned()),
    }
}

/// A JSON number: `-?(0|[1-9][0-9]*)(\.[0-9]*)?([eE][-+]?[0-9]+)?`.
fn is_number(text: &str) -> bool {
    let unsigned = text.strip_prefix('-').unwrap_or(text);
    let integer = unsigned.find(|char: char| !char.is_ascii_digit()).unwrap_or(unsigned.len());
    let (digits, rest) = unsigned.split_at(integer);
    let fraction = rest.strip_prefix('.').map_or(rest, |after| after.trim_start_matches(|char: char| char.is_ascii_digit()));
    let exponent = fraction.strip_prefix(['e', 'E']).map(|after| after.strip_prefix(['+', '-']).unwrap_or(after));
    let exponent_ok = exponent.is_none_or(|digits| !digits.is_empty() && digits.bytes().all(|byte| byte.is_ascii_digit()));
    let ends = exponent.is_some() || fraction.is_empty();
    !digits.is_empty() && (digits == "0" || !digits.starts_with('0')) && ends && exponent_ok
}

fn double_quoted(text: &str) -> Result<(String, &str), Malformed> {
    let mut inside = String::new();
    let mut chars = text.char_indices();
    while let Some((at, char)) = chars.next() {
        match char {
            '"' => return Ok((inside, &text[at + 1..])),
            '\\' => {
                let (_, escaped) = chars.next().ok_or(Malformed)?;
                inside.push(match escaped {
                    'n' => '\n',
                    't' => '\t',
                    'r' => '\r',
                    '0' => '\0',
                    '"' | '\\' | '/' | ' ' => escaped,
                    _ => return Err(Malformed),
                });
            }
            _ => inside.push(char),
        }
    }
    Err(Malformed)
}

fn single_quoted(text: &str) -> Result<(String, &str), Malformed> {
    let mut inside = String::new();
    let mut rest = text;
    loop {
        let quote = rest.find('\'').ok_or(Malformed)?;
        inside.push_str(&rest[..quote]);
        rest = &rest[quote + 1..];
        match rest.strip_prefix('\'') {
            Some(after) => {
                inside.push('\'');
                rest = after;
            }
            None => return Ok((inside, rest)),
        }
    }
}

/// The text after the mapping or sequence `text` opens with, skipping quoted text.
fn nested(text: &str, open: char) -> Result<&str, Malformed> {
    let close = if open == '{' { '}' } else { ']' };
    let mut depth = 0_usize;
    let mut quote = None;
    for (at, char) in text.char_indices() {
        match (quote, char) {
            (None, '"' | '\'') => quote = Some(char),
            (Some(open), _) if char == open => quote = None,
            (None, _) if char == open => depth += 1,
            (None, _) if char == close => {
                depth -= 1;
                if depth == 0 {
                    return Ok(&text[at + 1..]);
                }
            }
            _ => {}
        }
    }
    Err(Malformed)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn text(value: &str) -> Value {
        Value::Text(value.to_owned())
    }

    #[test]
    fn a_top_level_key_is_read_whole_and_never_from_a_deeper_line() {
        let title = |yaml: &str| top_level(&yaml.lines().collect::<Vec<_>>(), "title").and_then(|value| value.text());

        assert_eq!(title("title: Stop, then go\nconfig:\n  title: nested"), Some("Stop, then go".to_owned()));
        assert_eq!(title("  \"title\": 'a: b'"), Some("a: b".to_owned()));
        assert_eq!(title("title: >-\n  two\n  lines\nother: x"), Some("two lines".to_owned()));
        assert_eq!(title("config:\n  title: nested"), None);
        assert_eq!(title("titles: a"), None);
    }

    #[test]
    fn an_inline_block_is_a_flow_mapping() {
        let pairs = read(r#" shape: rect, label: "Hello, \"you\"", w: 40 "#).unwrap().pairs;

        assert_eq!(
            pairs,
            [
                ("shape".to_owned(), text("rect")),
                ("label".to_owned(), text("Hello, \"you\"")),
                ("w".to_owned(), Value::Number("40".to_owned()))
            ]
        );
    }

    #[test]
    fn a_block_over_several_lines_is_a_block_mapping() {
        let pairs = read("\n    shape: circle\n    other: 'a ''b'''  # note\n    label: a\n      long one\n  ").unwrap().pairs;

        assert_eq!(
            pairs,
            [("shape".to_owned(), text("circle")), ("other".to_owned(), text("a 'b'")), ("label".to_owned(), text("a long one"))]
        );
    }

    #[test]
    fn a_block_scalar_takes_the_lines_after_its_key() {
        let pairs = read("\n  label: |\n    This is a\n    multiline string\n  shape: rect\n").unwrap().pairs;

        assert_eq!(pairs, [("label".to_owned(), text("This is a\nmultiline string\n")), ("shape".to_owned(), text("rect"))]);
        assert_eq!(read("\n  label: >-\n    one\n    two\n").unwrap().pairs, [("label".to_owned(), text("one two"))]);
    }

    #[test]
    fn a_key_takes_the_deeper_lines_under_it_as_its_mapping_its_list_or_its_text() {
        let pairs = read("\n  a:\n    b: 1\n\n    c:\n      d: 2\n  e:\n    - 3\n  f:\n    long\n    text\n").unwrap().pairs;

        assert_eq!(pairs, [("a".to_owned(), Value::Nested), ("e".to_owned(), Value::Nested), ("f".to_owned(), text("long text"))]);
        assert_eq!(read("\n  a:\n    [1]\n").unwrap().pairs, [("a".to_owned(), Value::Nested)]);
        assert_eq!(read("\n  a: {b: 1}\n    c: 2\n"), Err(Malformed));
        assert_eq!(read("\n  a:\n    \"b\" c\n"), Err(Malformed));
    }

    #[test]
    fn json_values_are_resolved() {
        let values: Vec<Value> = ["true", "null", "-1.5e3", "01", "x"].iter().map(|plain| resolved(plain)).collect();

        assert_eq!(values, [Value::Bool(true), Value::Null, Value::Number("-1.5e3".to_owned()), text("01"), text("x")]);
    }

    #[test]
    fn a_nested_value_is_skipped_whole_and_only_values_javascript_counts_are_given() {
        let block = read("a: {b: '}'}, c: d, e: ''").unwrap();

        assert_eq!((block.given("a"), block.given("c"), block.given("e")), (Some(&Value::Nested), Some(&text("d")), None));
    }

    #[test]
    fn a_value_counts_as_given_as_javascript_judges_it() {
        let truthy: Vec<bool> = [text(""), text("0"), Value::Number("0".to_owned()), Value::Bool(false), Value::Null, Value::Nested]
            .iter()
            .map(Value::is_truthy)
            .collect();

        assert_eq!(truthy, [false, true, false, false, false, true]);
        assert_eq!([Value::Number("42".to_owned()).text(), Value::Null.text()], [Some("42".to_owned()), None]);
    }

    #[test]
    fn a_comment_ends_an_inline_block() {
        assert_eq!(read("# \"type\": \"actor\" }").unwrap().pairs, []);
        assert_eq!(read("a: 1 # b: 2").unwrap().pairs, [("a".to_owned(), Value::Number("1".to_owned()))]);
    }

    #[test]
    fn a_setting_is_read_from_the_front_matter_or_a_directive_the_last_scalar_counting() {
        let config =
            "---\ndescription: sets `name: a`\nconfig:\n  git:\n    name: 'b' # note\n---\n%%{init: {'git': { \"name\": \"c\", n: 2}}}%%";

        assert_eq!(setting(config, "name"), Some(text("c")));
        assert_eq!(setting(config, "n"), Some(Value::Number("2".to_owned())));
        assert_eq!(setting(&config[..config.find("%%").unwrap()], "name"), Some(text("b")));
        assert_eq!(setting(config, "other"), None);
        assert_eq!(setting("name: b\nname: {a: 1}", "name"), Some(text("b")));
    }

    #[test]
    fn every_scalar_a_key_is_given_is_read_and_a_mapping_left_out() {
        let config = "row: 1\na-row: 2\n- row: 3 # note: this, or not\nA: {row: x, 'row': \"4\"}\nrow:\n  column: 5\nrow: [6]\n";

        let given: Vec<Value> = scalars(config, "row").collect();

        assert_eq!(given, [text("4"), text("x"), Value::Number("3".to_owned()), Value::Number("1".to_owned())]);
    }

    #[test]
    fn a_mapping_is_the_text_in_its_braces_or_the_lines_deeper_than_its_key() {
        let config = "a:\n  places: # note\n    b: 1\n\n    places: é\n  c: 2\nplaces : { d: '}' } e\nplaces: { f";

        assert_eq!(mappings(config, "places"), [" # note\n    b: 1\n\n    places: é\n", " { d: '}' }", " { f"]);
    }

    #[test]
    fn broken_yaml_is_refused() {
        assert_eq!(read(" label: \"open "), Err(Malformed));
        assert_eq!(read(" a: 1, a: 2"), Err(Malformed));
        assert_eq!(read("\n  a: 1\n b: 2"), Err(Malformed));
    }
}
