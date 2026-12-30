//! Agreement with mermaid itself on the corpus, from the oracle's committed results, as each kind's `agreement` test
//! checks it: level A (accepts and refuses the same sources) and level B (the same meaning).

use std::fs;
use std::path::Path;

use serde_json::Value;

use crate::error::Error;
use crate::source::{Prepared, entity, grid, prepare};
use crate::style::{Classes, Declarations, Styling};

/// Reads every corpus diagram of `kind`, the name of its folder and of the oracle's results, and panics on every one
/// where mermaid and `read` disagree: one refuses it, or `ours`, what `read` made of it, differs from `theirs`,
/// the same lines out of the oracle's meaning.
///
/// A source is read as `render` reads it, but whatever its length: some of the corpus is longer than `render` takes.
/// A meaning may hold an `error`, where mermaid parses the source and fails on what it means.
pub(crate) fn assert_agrees<T>(
    kind: &str,
    read: impl Fn(&Prepared) -> Result<T, Error>,
    ours: impl Fn(&T) -> Vec<String>,
    theirs: impl Fn(&Value) -> Vec<String>,
) {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let verdicts = json(&root.join("oracle/results/parse.json"));
    let meanings = json(&root.join(format!("oracle/results/{kind}.json")));
    let folder = format!("{kind}/");
    let cases: Vec<(&String, &Value)> =
        verdicts["cases"].as_object().unwrap().iter().filter(|(path, _)| path.starts_with(&folder)).collect();
    let disagreements: Vec<String> = cases
        .iter()
        .filter_map(|(path, verdict)| {
            let source = fs::read_to_string(root.join("corpus").join(path)).unwrap();
            let meaning = meanings["cases"].get(path);
            assert_eq!(meaning.is_some(), verdict["accepted"].as_bool().unwrap(), "{path}: the oracle's results are of two runs");
            let prepared = prepare(&source);
            let outcome = grid::check_placements(&prepared.config).and_then(|()| read(&prepared));
            match (meaning.filter(|meaning| meaning.get("error").is_none()), outcome) {
                (Some(meaning), Ok(diagram)) => {
                    let (ours, theirs) = (ours(&diagram), theirs(meaning));
                    let differ = || format!("B {path}:\n  mermaid {}\n  here    {}", missing(&theirs, &ours), missing(&ours, &theirs));
                    (ours != theirs).then(differ)
                }
                (None, Err(_)) => None,
                (Some(_), Err(error)) => Some(format!("A {path}: mermaid accepts, here {error:?}")),
                (None, Ok(_)) => Some(format!("A {path}: mermaid refuses, here accepted")),
            }
        })
        .collect();

    assert!(!cases.is_empty(), "no corpus diagram of the kind {kind}");
    assert!(disagreements.is_empty(), "{} of {} cases:\n{}", disagreements.len(), cases.len(), disagreements.join("\n"));
}

fn json(path: &Path) -> Value {
    serde_json::from_str(&fs::read_to_string(path).unwrap()).unwrap()
}

/// The lines of `one` missing from `other`.
fn missing(one: &[String], other: &[String]) -> String {
    let missing: Vec<&str> = one.iter().filter(|line| !other.contains(line)).map(String::as_str).collect();
    if missing.is_empty() { "(same lines, another order)".to_owned() } else { missing.join(" | ") }
}

/// A label as mermaid's DOMPurify leaves it, for comparing with the oracle: unknown tags dropped, entities decoded.
pub(crate) fn sanitized(text: &str) -> String {
    let mut untagged = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(open) = rest.find('<') {
        let is_tag = rest[open + 1..].starts_with(|char: char| char.is_ascii_alphabetic() || char == '/');
        if let Some(close) = rest[open..].find('>').filter(|_| is_tag) {
            untagged.push_str(&rest[..open]);
            rest = &rest[open + close + 1..];
        } else {
            untagged.push_str(&rest[..=open]);
            rest = &rest[open + 1..];
        }
    }
    untagged.push_str(rest);
    entity::decoded(&untagged)
}

/// The text the oracle writes, `-` for none.
pub(crate) fn text(value: &Value) -> String {
    optional(value.as_str())
}

/// The classes the oracle's `styleClasses` define, a line each, as [`defined`] writes ours.
pub(crate) fn style_classes(value: &Value) -> Vec<String> {
    let mut classes = Classes::default();
    for class in value.as_array().unwrap() {
        classes.define(class["id"].as_str().unwrap(), declared(&class["styles"])).unwrap();
    }
    defined(&classes)
}

pub(crate) fn defined(classes: &Classes) -> Vec<String> {
    classes.listed().iter().map(|(name, declared)| format!("style class {name:?} {declared:?}")).collect()
}

/// The classes and the declarations the oracle says `part` is given.
pub(crate) fn given(part: &Value) -> String {
    let classes = part["given"].as_array().unwrap().iter().map(|class| class.as_str().unwrap().to_owned()).collect();
    format!("{:?}", Styling { classes, own: declared(&part["styles"]) })
}

fn declared(css: &Value) -> Declarations {
    Declarations::read(css.as_str().unwrap()).unwrap()
}

pub(crate) fn optional(text: Option<&str>) -> String {
    text.map_or_else(|| "-".to_owned(), sanitized)
}

/// What the compiler cannot ask of a new kind.
#[test]
fn every_kind_with_a_parser_is_compared_on_the_corpus_fuzzed_and_timed() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let text = |path: &str| fs::read_to_string(root.join(path)).unwrap_or_default();
    let folders = fs::read_dir(root.join("src")).unwrap().map(|entry| entry.unwrap().path());
    let kinds: Vec<String> = folders
        .filter(|folder| folder.join("parse/mod.rs").is_file())
        .map(|folder| folder.file_name().unwrap().to_string_lossy().into_owned())
        .collect();
    let missing: Vec<String> = kinds
        .iter()
        .flat_map(|kind| {
            let (fuzz_target, inputs) =
                if kind == "flowchart" { ("parse".to_owned(), "spike") } else { (format!("parse_{kind}"), kind.as_str()) };
            [
                (format!("src/{kind}/parse/mod.rs"), "mod agreement;".to_owned()),
                (format!("src/{kind}/mod.rs"), "fn counts(".to_owned()),
                ("fuzz/Cargo.toml".to_owned(), format!("name = \"{fuzz_target}\"")),
                (format!("fuzz/fuzz_targets/{fuzz_target}.rs"), format!("read_{kind}(")),
                ("benches/corpus.rs".to_owned(), format!("(\"{kind}\",")),
                ("benches/limits.rs".to_owned(), format!("tests/{inputs}/")),
            ]
        })
        .filter(|(path, needed)| !text(path).contains(needed.as_str()))
        .map(|(path, needed)| format!("{path} holds no `{needed}`"))
        .collect();

    assert_ne!(kinds, [""; 0]);
    assert_eq!(missing, [""; 0]);
}
