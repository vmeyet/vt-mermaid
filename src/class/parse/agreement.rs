//! Agreement with mermaid itself on every corpus class diagram, from the oracle's committed results: level A (accepts
//! and refuses the same sources) and level B (the same classes, members, namespaces, relations, notes and
//! styles).

use serde_json::Value;

use super::db::ClassDiagram;
use super::lexer::End;
use super::member::Member;
use super::{Limits, read};
use crate::agreement::{assert_agrees, defined, given, optional, sanitized, style_classes, text};
use crate::style::Styling;

/// Mermaid has no limit of its own on a class diagram.
const MERMAID: Limits = Limits { nodes: usize::MAX, edges: usize::MAX };

#[test]
fn the_parser_agrees_with_mermaid_on_the_corpus() {
    assert_agrees("class", |prepared| read(prepared, MERMAID), meaning_of, comparable);
}

fn list(value: &Value) -> Vec<String> {
    value.as_array().unwrap().iter().map(text).collect()
}

/// The oracle's meaning, each part one line, texts made comparable.
fn comparable(meaning: &Value) -> Vec<String> {
    let member = |member: &Value| {
        format!(
            "{} {:?} {} {:?} {:?}",
            text(&member["visibility"]),
            text(&member["id"]),
            text(&member["classifier"]),
            text(&member["parameters"]),
            text(&member["returnType"])
        )
    };
    let mut lines = vec![format!("direction {}", text(&meaning["direction"]))];
    lines.extend(meaning["classes"].as_array().unwrap().iter().map(|class| {
        let members: Vec<String> = class["members"].as_array().unwrap().iter().map(member).collect();
        let methods: Vec<String> = class["methods"].as_array().unwrap().iter().map(member).collect();
        format!(
            "class {:?} {:?} {:?} {:?} {members:?} {methods:?} {} {}",
            text(&class["id"]),
            text(&class["type"]),
            text(&class["label"]),
            list(&class["annotations"]),
            text(&class["parent"]),
            given(class)
        )
    }));
    lines.extend(style_classes(&meaning["styleClasses"]));
    lines.extend(meaning["namespaces"].as_array().unwrap().iter().map(|namespace| {
        format!(
            "namespace {:?} {:?} {} {:?} {:?}",
            text(&namespace["id"]),
            text(&namespace["label"]),
            text(&namespace["parent"]),
            list(&namespace["classes"]),
            list(&namespace["notes"])
        )
    }));
    lines.extend(meaning["relations"].as_array().unwrap().iter().map(|relation| {
        format!(
            "relation {:?} {:?} {} {} {} {:?} {:?} {:?}",
            text(&relation["id1"]),
            text(&relation["id2"]),
            relation["type1"],
            relation["type2"],
            relation["lineType"],
            text(&relation["title1"]),
            text(&relation["title2"]),
            text(&relation["title"])
        )
    }));
    lines.extend(
        meaning["notes"].as_array().unwrap().iter().map(|note| {
            format!("note {} {:?} {:?} {}", text(&note["id"]), text(&note["class"]), text(&note["text"]), text(&note["parent"]))
        }),
    );
    lines
}

fn meaning_of(diagram: &ClassDiagram) -> Vec<String> {
    let member = |member: &Member| {
        let call = member.call.as_ref();
        format!(
            "{} {:?} {} {:?} {:?}",
            sanitized(&member.visibility),
            sanitized(&member.name),
            sanitized(&member.classifier),
            optional(call.map(|call| call.parameters.as_str())),
            optional(call.map(|call| call.returns.as_str()))
        )
    };
    let mut lines = vec![format!("direction {:?}", diagram.direction)];
    lines.extend(diagram.classes.iter().map(|class| {
        let members: Vec<String> = class.attributes.iter().map(member).collect();
        let methods: Vec<String> = class.methods.iter().map(member).collect();
        let annotations: Vec<String> = class.annotations.iter().map(|annotation| sanitized(annotation)).collect();
        format!(
            "class {:?} {:?} {:?} {annotations:?} {members:?} {methods:?} {} {:?}",
            sanitized(&class.id),
            sanitized(&class.generic),
            sanitized(&class.label),
            optional(class.namespace.as_deref()),
            Styling { classes: class.styling.given.clone(), own: class.styling.applied }
        )
    }));
    lines.extend(defined(&diagram.style_sheet.defined));
    lines.extend(diagram.namespaces.iter().map(|namespace| {
        let classes: Vec<String> = namespace.classes.iter().map(|class| sanitized(class)).collect();
        format!(
            "namespace {:?} {:?} {} {classes:?} {:?}",
            sanitized(&namespace.id),
            sanitized(&namespace.label),
            optional(namespace.parent.as_deref()),
            namespace.notes
        )
    }));
    lines.extend(diagram.relations.iter().map(|relation| {
        format!(
            "relation {:?} {:?} {} {} {} {:?} {:?} {:?}",
            sanitized(&relation.from),
            sanitized(&relation.to),
            end(relation.from_end),
            end(relation.to_end),
            u8::from(relation.dotted),
            sanitized(&relation.from_text),
            sanitized(&relation.to_text),
            optional(relation.label.as_deref())
        )
    }));
    lines.extend(diagram.notes.iter().map(|note| {
        format!(
            "note {} {:?} {:?} {}",
            note.id,
            optional(note.class.as_deref()),
            sanitized(&note.text),
            optional(note.namespace.as_deref())
        )
    }));
    lines
}

/// Mermaid's `relationType` number, or `"none"` as JSON writes it.
fn end(end: Option<End>) -> String {
    match end {
        None => "\"none\"".to_owned(),
        Some(End::Aggregation) => "0".to_owned(),
        Some(End::Extension) => "1".to_owned(),
        Some(End::Composition) => "2".to_owned(),
        Some(End::Dependency) => "3".to_owned(),
        Some(End::Lollipop) => "4".to_owned(),
    }
}
