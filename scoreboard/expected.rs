//! What each diagram means, from the oracle's level B results: the labels a drawing must show and its arrowheads.

use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fs;
use std::path::Path;

use serde::Deserialize;
use serde::de::DeserializeOwned;

use crate::kind::Kind;
use crate::words::{labels, words};

/// The labels a drawing of one input must show, each as the words it is made of, and how many arrowheads it has.
///
/// A sequence diagram's participants count as nodes, its messages and notes as edges.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Expected {
    pub(crate) node_labels: Vec<Vec<String>>,
    pub(crate) edge_labels: Vec<Vec<String>>,
    pub(crate) arrows: usize,
}

#[derive(Debug, Deserialize)]
struct Results<C> {
    cases: BTreeMap<String, C>,
}

#[derive(Debug, Deserialize)]
struct Case {
    nodes: Vec<Node>,
    edges: Vec<Edge>,
}

#[derive(Debug, Deserialize)]
struct Node {
    text: String,
    shape: Option<String>,
}

/// The shapes of a flowchart mermaid draws without the label written for them, by each of their names.
const BARE_SHAPES: [&str; 21] = [
    "sm-circ",
    "start",
    "small-circle",
    "fr-circ",
    "stop",
    "framed-circle",
    "fork",
    "join",
    "hourglass",
    "collate",
    "bolt",
    "com-link",
    "lightning-bolt",
    "f-circ",
    "junction",
    "filled-circle",
    "cross-circ",
    "summary",
    "crossed-circle",
    "anchor",
    "choice",
];

#[derive(Debug, Deserialize)]
struct Edge {
    text: String,
    #[serde(rename = "type")]
    kind: String,
}

#[derive(Debug, Deserialize)]
struct Sequence {
    actors: Vec<Actor>,
    messages: Vec<Message>,
}

#[derive(Debug, Deserialize)]
struct Actor {
    description: String,
}

/// An entry of mermaid's `messages`: a message, a note, a block's start or end, an activation…
#[derive(Debug, Deserialize)]
struct Message {
    message: serde_json::Value,
    #[serde(rename = "type")]
    kind: String,
}

#[derive(Debug, Deserialize)]
struct State {
    nodes: Vec<StateNode>,
    edges: Vec<StateEdge>,
}

#[derive(Debug, Deserialize)]
struct StateNode {
    shape: Option<String>,
    label: Option<String>,
    description: Vec<String>,
}

#[derive(Debug, Deserialize)]
struct StateEdge {
    label: String,
    arrowhead: String,
}

/// The shapes of a state diagram that show their label: a dot, a bar, a choice, a region and a note's group do not.
const LABELLED_SHAPES: [&str; 5] = ["rect", "rectWithTitle", "roundedWithTitle", "note", "-"];

#[derive(Debug, Deserialize)]
struct Class {
    classes: Vec<ClassBox>,
    relations: Vec<Relation>,
    notes: Vec<Note>,
}

#[derive(Debug, Deserialize)]
struct ClassBox {
    label: String,
    members: Vec<Member>,
    methods: Vec<Member>,
}

#[derive(Debug, Deserialize)]
struct Member {
    id: String,
    parameters: Option<String>,
    #[serde(rename = "returnType")]
    returns: Option<String>,
}

#[derive(Debug, Deserialize)]
struct Relation {
    type1: serde_json::Value,
    type2: serde_json::Value,
    title1: String,
    title2: String,
    title: Option<String>,
}

#[derive(Debug, Deserialize)]
struct Note {
    text: String,
}

#[derive(Debug, Deserialize)]
struct Er {
    entities: Vec<ErEntity>,
    relationships: Vec<ErRelationship>,
}

#[derive(Debug, Deserialize)]
struct ErEntity {
    label: String,
    alias: String,
    attributes: Vec<ErAttribute>,
}

#[derive(Debug, Deserialize)]
struct ErAttribute {
    #[serde(rename = "type")]
    kind: String,
    name: String,
    keys: Vec<String>,
    comment: String,
}

#[derive(Debug, Deserialize)]
struct ErRelationship {
    #[serde(rename = "roleA")]
    role: String,
}

#[derive(Debug, Deserialize)]
struct Block {
    blocks: Vec<BlockNode>,
    edges: Vec<BlockEdge>,
}

#[derive(Debug, Deserialize)]
struct BlockNode {
    label: String,
    #[serde(rename = "type")]
    kind: String,
    children: Vec<BlockNode>,
}

#[derive(Debug, Deserialize)]
struct BlockEdge {
    label: String,
    #[serde(rename = "arrowTypeStart")]
    start: String,
    #[serde(rename = "arrowTypeEnd")]
    end: String,
}

#[derive(Debug, Deserialize)]
struct Architecture {
    groups: Vec<Titled>,
    services: Vec<Service>,
    edges: Vec<ArchitectureEdge>,
}

#[derive(Debug, Deserialize)]
struct Titled {
    title: Option<String>,
}

#[derive(Debug, Deserialize)]
struct Service {
    id: String,
    title: Option<String>,
}

#[derive(Debug, Deserialize)]
struct ArchitectureEdge {
    lhs: ArchitectureEnd,
    rhs: ArchitectureEnd,
    title: Option<String>,
}

#[derive(Debug, Deserialize)]
struct ArchitectureEnd {
    into: bool,
}

#[derive(Debug, Deserialize)]
struct Requirement {
    requirements: Vec<RequirementBox>,
    elements: Vec<Element>,
    relations: Vec<RequirementRelation>,
}

#[derive(Debug, Deserialize)]
struct RequirementBox {
    name: String,
    id: String,
    text: String,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct Element {
    name: String,
    #[serde(rename = "type")]
    kind: String,
    doc_ref: String,
}

#[derive(Debug, Deserialize)]
struct RequirementRelation {
    #[serde(rename = "type")]
    kind: String,
}

#[derive(Debug, Deserialize)]
struct Mindmap {
    topics: Vec<Topic>,
}

#[derive(Debug, Deserialize)]
struct Topic {
    text: String,
}

#[derive(Debug, Deserialize)]
struct Journey {
    tasks: Vec<JourneyTask>,
}

#[derive(Debug, Deserialize)]
struct JourneyTask {
    section: String,
    name: String,
    actors: Vec<String>,
}

#[derive(Debug, Deserialize)]
struct Timeline {
    sections: Vec<String>,
    periods: Vec<Period>,
}

#[derive(Debug, Deserialize)]
struct Period {
    section: String,
    text: String,
    events: Vec<String>,
}

#[derive(Debug, Deserialize)]
struct Git {
    branches: Vec<String>,
    commits: Vec<GitCommit>,
}

#[derive(Debug, Deserialize)]
struct GitCommit {
    id: String,
    tags: Vec<String>,
}

#[derive(Debug, Deserialize)]
struct Gantt {
    sections: Vec<String>,
    tasks: Vec<GanttTask>,
}

#[derive(Debug, Deserialize)]
struct GanttTask {
    name: String,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct Pie {
    show_data: bool,
    slices: Vec<PieSlice>,
}

#[derive(Debug, Deserialize)]
struct PieSlice {
    label: String,
    value: String,
}

/// Every diagram of `kind` the oracle accepted, by its path under `corpus/`.
pub(crate) fn read(results: &Path, kind: Kind) -> Result<BTreeMap<String, Expected>, Box<dyn Error>> {
    let json = fs::read_to_string(results)?;
    Ok(match kind {
        Kind::Flowchart => meanings(&json, Expected::of)?,
        Kind::Sequence => meanings(&json, Expected::of_sequence)?,
        Kind::State => meanings(&json, Expected::of_state)?,
        Kind::Class => meanings(&json, Expected::of_class)?,
        Kind::Er => meanings(&json, Expected::of_er)?,
        Kind::Block => meanings(&json, Expected::of_block)?,
        Kind::Architecture => meanings(&json, Expected::of_architecture)?,
        Kind::Requirement => meanings(&json, Expected::of_requirement)?,
        Kind::Mindmap => meanings(&json, Expected::of_mindmap)?,
        Kind::Journey => meanings(&json, Expected::of_journey)?,
        Kind::Timeline => meanings(&json, Expected::of_timeline)?,
        Kind::Git => meanings(&json, Expected::of_git)?,
        Kind::Gantt => meanings(&json, Expected::of_gantt)?,
        Kind::Pie => meanings(&json, Expected::of_pie)?,
    })
}

fn meanings<C: DeserializeOwned>(json: &str, expected: impl Fn(&C) -> Expected) -> serde_json::Result<BTreeMap<String, Expected>> {
    let results: Results<C> = serde_json::from_str(json)?;
    Ok(results.cases.iter().map(|(path, case)| (path.clone(), expected(case))).collect())
}

impl Expected {
    /// The same with the words of `title` as one more node label, where the diagram has a node to draw under it.
    pub(crate) fn under(self, title: Option<String>) -> Self {
        let title = title.filter(|_| !self.node_labels.is_empty()).map(|title| words(&title));
        Self { node_labels: self.node_labels.into_iter().chain(title).collect(), ..self }
    }

    /// Messages and notes are what happens: a block's text is left out, as tools draw blocks their own way.
    fn of_sequence(case: &Sequence) -> Self {
        let said = case.messages.iter().filter(|message| message.kind == "NOTE" || sequence_arrowheads(&message.kind).is_some());
        Self {
            node_labels: labels(case.actors.iter().map(|actor| actor.description.as_str())),
            edge_labels: labels(said.filter_map(|message| message.message.as_str())),
            arrows: case.messages.iter().filter_map(|message| sequence_arrowheads(&message.kind)).sum(),
        }
    }

    /// A state's label and descriptions, a composite state's title and a note's text are node labels; each transition
    /// has an arrowhead, a note's link none.
    fn of_state(case: &State) -> Self {
        let labelled = case.nodes.iter().filter(|node| LABELLED_SHAPES.contains(&node.shape.as_deref().unwrap_or("-")));
        let texts = labelled.flat_map(|node| node.label.iter().chain(&node.description));
        Self {
            node_labels: labels(texts.map(String::as_str)),
            edge_labels: labels(case.edges.iter().map(|edge| edge.label.as_str())),
            arrows: case.edges.iter().filter(|edge| edge.arrowhead == "normal").count(),
        }
    }

    /// A class's name and each member's name, parameters and return type are its labels, a generic type's `~` a
    /// space, as tools draw it `<T>`; a relation's label and the texts at its ends are edge labels, and each typed end
    /// a head.
    fn of_class(case: &Class) -> Self {
        let generic = |text: &str| words(&text.replace('~', " "));
        let member = |member: &Member| {
            let call = [member.parameters.as_deref(), member.returns.as_deref()].into_iter().flatten().collect::<Vec<_>>().join(" ");
            generic(&format!("{} {call}", member.id))
        };
        let members = case.classes.iter().flat_map(|class| class.members.iter().chain(&class.methods).map(member));
        let names = case.classes.iter().map(|class| generic(&class.label));
        let notes = case.notes.iter().map(|note| words(&note.text));
        let texts = case.relations.iter().flat_map(|relation| {
            let ends = [&relation.title1, &relation.title2].into_iter().filter(|text| *text != "none").map(|text| words(text));
            ends.chain(relation.title.as_deref().map(words))
        });
        let typed = |end: &serde_json::Value| usize::from(end.is_number());
        Self {
            node_labels: names.chain(members).chain(notes).filter(|words| !words.is_empty()).collect(),
            edge_labels: texts.filter(|words| !words.is_empty()).collect(),
            arrows: case.relations.iter().map(|relation| typed(&relation.type1) + typed(&relation.type2)).sum(),
        }
    }

    /// An entity's alias, else its name, and each attribute's type, name, keys and comment are its labels; a
    /// relationship's role is an edge label; no head is counted.
    fn of_er(case: &Er) -> Self {
        let names = case.entities.iter().map(|entity| words(if entity.alias.is_empty() { &entity.label } else { &entity.alias }));
        let attributes = case.entities.iter().flat_map(|entity| {
            entity.attributes.iter().map(|attribute| {
                words(&format!("{} {} {} {}", attribute.kind, attribute.name, attribute.keys.join(" "), attribute.comment))
            })
        });
        Self {
            node_labels: names.chain(attributes).filter(|words| !words.is_empty()).collect(),
            edge_labels: labels(case.relationships.iter().map(|relationship| relationship.role.as_str())),
            arrows: 0,
        }
    }

    /// Each block's label, a composite's included, is a node label, a space showing none and a block arrow's
    /// `&nbsp;` padding a space, as mermaid shows it; an edge's label is an edge label, and each pointed end a head.
    fn of_block(case: &Block) -> Self {
        let mut blocks: Vec<&BlockNode> = case.blocks.iter().collect();
        let mut shown = Vec::new();
        while let Some(block) = blocks.pop() {
            if block.kind != "space" {
                shown.push(words(&block.label.replace("&nbsp;", " ")));
            }
            blocks.extend(&block.children);
        }
        Self {
            node_labels: shown.into_iter().filter(|words| !words.is_empty()).collect(),
            edge_labels: labels(case.edges.iter().map(|edge| edge.label.as_str())),
            arrows: case.edges.iter().map(|edge| arrowheads(&edge.start) + arrowheads(&edge.end)).sum(),
        }
    }

    /// Each service's title, else its id, and each group's title are node labels, a junction showing none; an edge's
    /// title is an edge label, and each end with an arrow a head.
    fn of_architecture(case: &Architecture) -> Self {
        let services = case.services.iter().map(|service| service.title.as_deref().unwrap_or(&service.id));
        let groups = case.groups.iter().filter_map(|group| group.title.as_deref());
        Self {
            node_labels: labels(services.chain(groups)),
            edge_labels: labels(case.edges.iter().filter_map(|edge| edge.title.as_deref())),
            arrows: case.edges.iter().map(|edge| usize::from(edge.lhs.into) + usize::from(edge.rhs.into)).sum(),
        }
    }

    /// Each requirement's name, id and text and each element's name, type and document are node labels, a requirement's
    /// type, risk and verification left out as each tool words them its own way; a relation's type is an edge label, and
    /// each relation but `contains`, which mermaid draws from a crossed circle, a head.
    fn of_requirement(case: &Requirement) -> Self {
        let requirements = case.requirements.iter().flat_map(|RequirementBox { name, id, text }| [name, id, text]);
        let elements = case.elements.iter().flat_map(|Element { name, kind, doc_ref }| [name, kind, doc_ref]);
        Self {
            node_labels: labels(requirements.chain(elements).map(String::as_str)),
            edge_labels: case.relations.iter().map(|relation| words(&relation.kind)).collect(),
            arrows: case.relations.iter().filter(|relation| relation.kind != "contains").count(),
        }
    }

    /// Each topic's text is a node label, its icon left out as each tool draws or names it its own way; no head is counted.
    fn of_mindmap(case: &Mindmap) -> Self {
        Self { node_labels: labels(case.topics.iter().map(|topic| topic.text.as_str())), edge_labels: Vec::new(), arrows: 0 }
    }

    /// Each task's name and the section it is in are node labels, each actor an edge label; no head is counted. A section
    /// without a task shows none, as mermaid draws none, and a score neither, as mermaid draws a face for it.
    fn of_journey(case: &Journey) -> Self {
        let texts: BTreeSet<&str> = case.tasks.iter().flat_map(|task| [task.section.as_str(), task.name.as_str()]).collect();
        let actors: BTreeSet<&str> = case.tasks.iter().flat_map(|task| &task.actors).map(String::as_str).collect();
        Self { node_labels: labels(texts), edge_labels: labels(actors), arrows: 0 }
    }

    /// Each section's title and each period are node labels, each event an edge label; no head is counted. Once there
    /// are sections, mermaid draws none of the periods written before the first.
    fn of_timeline(case: &Timeline) -> Self {
        let periods = case.periods.iter().filter(|period| case.sections.is_empty() || !period.section.is_empty());
        let texts = case.sections.iter().chain(periods.clone().map(|period| &period.text));
        let events = periods.flat_map(|period| &period.events);
        Self { node_labels: labels(texts.map(String::as_str)), edge_labels: labels(events.map(String::as_str)), arrows: 0 }
    }

    /// Each branch's name, each commit id written in the source and each tag are node labels; an id mermaid generates is
    /// random, so it shows none.
    fn of_git(case: &Git) -> Self {
        let ids = case.commits.iter().map(|commit| &commit.id).filter(|id| !is_generated_id(id));
        let tags = case.commits.iter().flat_map(|commit| &commit.tags);
        let texts = case.branches.iter().chain(ids).chain(tags);
        Self { node_labels: labels(texts.map(String::as_str)), edge_labels: Vec::new(), arrows: 0 }
    }

    /// Each section's title and each task's name are node labels; no head is counted.
    fn of_gantt(case: &Gantt) -> Self {
        let texts = case.sections.iter().chain(case.tasks.iter().map(|task| &task.name));
        Self { node_labels: labels(texts.map(String::as_str)), edge_labels: Vec::new(), arrows: 0 }
    }

    /// Each slice's label is a node label, a slice too small for mermaid's pie included, as its legend names it, and each
    /// value an edge label where `showData` asks for it. No percentage is counted, as mermaid leaves some out and each tool
    /// rounds them its own way; no head is either.
    fn of_pie(case: &Pie) -> Self {
        let values = case.slices.iter().filter(|_| case.show_data).map(|slice| &slice.value);
        Self { node_labels: labels(case.slices.iter().map(|slice| &slice.label)), edge_labels: labels(values), arrows: 0 }
    }

    /// Each node's text is a label but for a shape mermaid draws bare, and each edge's text; each pointed end is a head.
    fn of(case: &Case) -> Self {
        let labelled = case.nodes.iter().filter(|node| !node.shape.as_deref().is_some_and(|shape| BARE_SHAPES.contains(&shape)));
        Self {
            node_labels: labels(labelled.map(|node| node.text.as_str())),
            edge_labels: labels(case.edges.iter().map(|edge| edge.text.as_str())),
            arrows: case.edges.iter().map(|edge| arrowheads(&edge.kind)).sum(),
        }
    }
}

/// The oracle writes every id mermaid generates as `id-<n>`.
fn is_generated_id(id: &str) -> bool {
    id.strip_prefix("id-").is_some_and(|number| !number.is_empty() && number.bytes().all(|byte| byte.is_ascii_digit()))
}

fn arrowheads(kind: &str) -> usize {
    match kind {
        "arrow_point" => 1,
        "double_arrow_point" => 2,
        _ => 0,
    }
}

/// The arrowheads a message draws, none for an entry that is not a message: an open (`->`) or a crossed (`-x`) end
/// has none, a two-way message two.
fn sequence_arrowheads(kind: &str) -> Option<usize> {
    match kind {
        "SOLID_OPEN" | "DOTTED_OPEN" | "SOLID_CROSS" | "DOTTED_CROSS" => Some(0),
        "BIDIRECTIONAL_SOLID" | "BIDIRECTIONAL_DOTTED" => Some(2),
        _ if kind.starts_with("SOLID") || kind.starts_with("DOTTED") || kind.starts_with("STICK") => Some(1),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_flowchart_shape_mermaid_draws_bare_expects_no_label() {
        let node = |shape: Option<&str>| Node { text: "Go".to_owned(), shape: shape.map(str::to_owned) };
        let case = Case { nodes: vec![node(Some("fork")), node(Some("rect")), node(None)], edges: Vec::new() };

        assert_eq!(Expected::of(&case).node_labels, [["Go"], ["Go"]]);
    }

    #[test]
    fn a_two_way_message_has_two_heads_an_open_or_crossed_one_none_and_a_block_is_no_message() {
        let heads: Vec<Option<usize>> =
            ["BIDIRECTIONAL_DOTTED", "SOLID", "STICK_ARROW_TOP_REVERSE", "DOTTED_OPEN", "SOLID_CROSS", "LOOP_START", "NOTE"]
                .iter()
                .map(|kind| sequence_arrowheads(kind))
                .collect();

        assert_eq!(heads, [Some(2), Some(1), Some(1), Some(0), Some(0), None, None]);
    }

    #[test]
    fn a_state_shows_its_label_and_descriptions_and_a_start_dot_shows_nothing() {
        let json = r#"{"nodes": [
            {"shape": "stateStart", "label": "root_start", "description": []},
            {"shape": "rectWithTitle", "label": "Idle", "description": ["waits"]},
            {"shape": "note", "label": "a note", "description": []}
        ], "edges": [{"label": "go", "arrowhead": "normal"}, {"label": "", "arrowhead": "none"}]}"#;

        let expected = Expected::of_state(&serde_json::from_str(json).unwrap());

        assert_eq!(expected.node_labels, [vec!["Idle"], vec!["waits"], vec!["a", "note"]]);
        assert_eq!((expected.edge_labels.len(), expected.arrows), (1, 1));
    }

    #[test]
    fn a_block_shows_its_label_a_space_nothing_and_each_pointed_end_is_a_head() {
        let json = r#"{"blocks": [
            {"label": "id-1", "type": "space", "children": []},
            {"label": "", "type": "composite", "children": [{"label": "&nbsp;&nbsp;", "type": "block_arrow", "children": []}]},
            {"label": "A label", "type": "na", "children": []}
        ], "edges": [
            {"label": "go", "arrowTypeStart": "arrow_point", "arrowTypeEnd": "arrow_point"},
            {"label": "", "arrowTypeStart": "arrow_open", "arrowTypeEnd": "arrow_cross"}
        ]}"#;

        let expected = Expected::of_block(&serde_json::from_str(json).unwrap());

        assert_eq!(expected.node_labels, [vec!["A", "label"]]);
        assert_eq!((expected.edge_labels, expected.arrows), (vec![vec!["go".to_owned()]], 2));
    }

    #[test]
    fn a_title_is_one_more_label_over_a_diagram_with_a_node_only() {
        let labels = |node_labels: Vec<Vec<String>>| {
            Expected { node_labels, edge_labels: Vec::new(), arrows: 0 }.under(Some("My **plan**".to_owned())).node_labels
        };

        assert_eq!(labels(vec![words("a")]), [words("a"), words("My plan")]);
        assert_eq!(labels(Vec::new()), Vec::<Vec<String>>::new());
    }

    #[test]
    fn a_service_shows_its_title_else_its_id_a_group_its_title_and_each_end_with_an_arrow_is_a_head() {
        let json = r#"{"groups": [{"title": "Cloud"}, {"title": null}],
            "services": [{"id": "db", "title": "Main DB"}, {"id": "api", "title": null}],
            "edges": [
                {"lhs": {"into": true}, "rhs": {"into": true}, "title": "reads"},
                {"lhs": {"into": false}, "rhs": {"into": false}, "title": null}
            ]}"#;

        let expected = Expected::of_architecture(&serde_json::from_str(json).unwrap());

        assert_eq!(expected.node_labels, [vec!["Main", "DB"], vec!["api"], vec!["Cloud"]]);
        assert_eq!((expected.edge_labels, expected.arrows), (vec![vec!["reads".to_owned()]], 2));
    }

    #[test]
    fn a_requirement_shows_its_name_id_and_text_and_each_relation_but_a_containment_is_a_head() {
        let json = r#"{"requirements": [
            {"name": "fast", "type": "Functional Requirement", "id": "1", "text": "be **fast**", "risk": "", "verifyMethod": "Test"}
        ], "elements": [{"name": "doc", "type": "", "docRef": "a/b"}],
            "relations": [{"type": "contains"}, {"type": "satisfies"}]}"#;

        let expected = Expected::of_requirement(&serde_json::from_str(json).unwrap());

        assert_eq!(expected.node_labels, [vec!["fast"], vec!["1"], vec!["be", "fast"], vec!["doc"], vec!["a/b"]]);
        assert_eq!((expected.edge_labels, expected.arrows), (vec![vec!["contains".to_owned()], vec!["satisfies".to_owned()]], 1));
    }

    #[test]
    fn a_mindmap_shows_each_topic_s_text_and_no_icon_nor_head() {
        let json = r#"{"topics": [
            {"id": "root", "text": "Plan<br/>it **all**", "parent": null, "icon": null},
            {"id": "a", "text": "Read", "parent": 0, "icon": "fa fa-book"}
        ]}"#;

        let expected = Expected::of_mindmap(&serde_json::from_str(json).unwrap());

        assert_eq!(expected.node_labels, [vec!["Plan", "it", "all"], vec!["Read"]]);
        assert_eq!((expected.edge_labels.len(), expected.arrows), (0, 0));
    }

    #[test]
    fn a_journey_shows_each_section_holding_tasks_each_task_and_each_actor_once_but_no_score() {
        let json = r#"{"title": "A day", "sections": ["Work", "Empty"], "tasks": [
            {"section": "", "name": "Wake", "score": "5", "actors": [""]},
            {"section": "Work", "name": "Make tea", "score": "NaN", "actors": ["Me", "Cat"]},
            {"section": "Work", "name": "Do work", "score": "1", "actors": ["Me"]}
        ]}"#;

        let expected = Expected::of_journey(&serde_json::from_str(json).unwrap());

        assert_eq!(expected.node_labels, [vec!["Do", "work"], vec!["Make", "tea"], vec!["Wake"], vec!["Work"]]);
        assert_eq!((expected.edge_labels, expected.arrows), (vec![vec!["Cat".to_owned()], vec!["Me".to_owned()]], 0));
    }

    #[test]
    fn a_pie_chart_shows_every_slice_and_its_value_only_where_asked_for() {
        let pie = |show_data: bool| {
            let json = format!(
                r#"{{"showData": {show_data}, "slices": [{{"label": "Big cats", "value": "99.5"}}, {{"label": "Rats", "value": "0"}}]}}"#
            );
            Expected::of_pie(&serde_json::from_str(&json).unwrap())
        };

        assert_eq!(pie(false).node_labels, [vec!["Big", "cats"], vec!["Rats"]]);
        assert_eq!((pie(false).edge_labels.len(), pie(true).edge_labels), (0, vec![vec!["99.5".to_owned()], vec!["0".to_owned()]]));
    }

    #[test]
    fn a_timeline_shows_its_sections_and_periods_its_events_and_no_period_before_the_first_section() {
        let json = r#"{"sections": ["Early"], "periods": [
            {"section": "", "text": "1999 ", "events": ["unseen"]},
            {"section": "Early", "text": "2002 ", "events": ["LinkedIn", "<b>Google</b> Search"]}
        ]}"#;

        let expected = Expected::of_timeline(&serde_json::from_str(json).unwrap());

        assert_eq!(expected.node_labels, [vec!["Early"], vec!["2002"]]);
        assert_eq!(expected.edge_labels, [vec!["LinkedIn"], vec!["Google", "Search"]]);
        assert_eq!(expected.arrows, 0);
    }

    #[test]
    fn a_timeline_without_sections_shows_every_period() {
        let json = r#"{"sections": [], "periods": [{"section": "", "text": "2002 ", "events": []}]}"#;

        assert_eq!(Expected::of_timeline(&serde_json::from_str(json).unwrap()).node_labels, [vec!["2002"]]);
    }

    #[test]
    fn a_git_graph_shows_its_branches_the_ids_written_and_its_tags_but_no_generated_id() {
        let json = r#"{"branches": ["main", "develop"], "commits": [
            {"id": "id-1", "tags": []},
            {"id": "release", "tags": ["v1.0", "cherry-pick:release"]}
        ]}"#;

        let expected = Expected::of_git(&serde_json::from_str(json).unwrap());

        assert_eq!(expected.node_labels, [vec!["main"], vec!["develop"], vec!["release"], vec!["v1.0"], vec!["cherry-pick:release"]]);
        assert_eq!((expected.edge_labels.len(), expected.arrows), (0, 0));
    }

    #[test]
    fn a_gantt_chart_shows_its_sections_and_task_names() {
        let json = r#"{"sections": ["Build"], "tasks": [
            {"name": "Design   "},
            {"name": "Ship it"}
        ]}"#;

        let expected = Expected::of_gantt(&serde_json::from_str(json).unwrap());

        assert_eq!(expected.node_labels, [vec!["Build"], vec!["Design"], vec!["Ship", "it"]]);
        assert_eq!((expected.edge_labels.len(), expected.arrows), (0, 0));
    }

    #[test]
    fn an_id_is_generated_only_when_it_is_id_and_a_number() {
        assert_eq!(
            [is_generated_id("id-12"), is_generated_id("id-"), is_generated_id("id-a1"), is_generated_id("fix-1")],
            [true, false, false, false]
        );
    }

    #[test]
    fn a_double_arrow_has_two_heads_and_an_open_line_none() {
        assert_eq!([arrowheads("double_arrow_point"), arrowheads("arrow_point"), arrowheads("arrow_open")], [2, 1, 0]);
    }
}
