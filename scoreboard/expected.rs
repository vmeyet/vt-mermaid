//! What each diagram means, from the oracle's level B results: the labels a drawing must show and its arrowheads.

use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fs;
use std::path::Path;

use serde::Deserialize;

use crate::lines::ARROWS;

/// The diagram kinds on the board.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Kind {
    Flowchart,
    Sequence,
    State,
    Class,
    Er,
    Block,
    Architecture,
    Requirement,
    Mindmap,
    Journey,
    Timeline,
    Git,
    Gantt,
}

impl Kind {
    pub(crate) const ALL: [Self; 13] = [
        Self::Flowchart,
        Self::Sequence,
        Self::State,
        Self::Class,
        Self::Er,
        Self::Block,
        Self::Architecture,
        Self::Requirement,
        Self::Mindmap,
        Self::Journey,
        Self::Timeline,
        Self::Git,
        Self::Gantt,
    ];

    /// Its folder under `corpus/` and its oracle file's name.
    pub(crate) fn name(self) -> &'static str {
        match self {
            Self::Flowchart => "flowchart",
            Self::Sequence => "sequence",
            Self::State => "state",
            Self::Class => "class",
            Self::Er => "er",
            Self::Block => "block",
            Self::Architecture => "architecture",
            Self::Requirement => "requirement",
            Self::Mindmap => "mindmap",
            Self::Journey => "journey",
            Self::Timeline => "timeline",
            Self::Git => "git",
            Self::Gantt => "gantt",
        }
    }

    /// What one input is called on the board.
    pub(crate) fn noun(self) -> &'static str {
        match self {
            Self::Flowchart => "flowchart",
            Self::Sequence => "sequence diagram",
            Self::State => "state diagram",
            Self::Class => "class diagram",
            Self::Er => "ER diagram",
            Self::Block => "block diagram",
            Self::Architecture => "architecture diagram",
            Self::Requirement => "requirement diagram",
            Self::Mindmap => "mindmap",
            Self::Journey => "user journey",
            Self::Timeline => "timeline",
            Self::Git => "git graph",
            Self::Gantt => "gantt chart",
        }
    }

    /// The kind measured without `--kind`; flowcharts were there first, so their files keep the names without a kind.
    pub(crate) const DEFAULT: Self = Self::Flowchart;

    pub(crate) fn named(name: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|kind| kind.name() == name)
    }

    /// Its column and section title on the comparison page.
    pub(crate) fn heading(self) -> &'static str {
        match self {
            Self::Flowchart => "Flowchart",
            Self::Sequence => "Sequence",
            Self::State => "State",
            Self::Class => "Class",
            Self::Er => "ER",
            Self::Block => "Block",
            Self::Architecture => "Architecture",
            Self::Requirement => "Requirement",
            Self::Mindmap => "Mindmap",
            Self::Journey => "Journey",
            Self::Timeline => "Timeline",
            Self::Git => "Git graph",
            Self::Gantt => "Gantt",
        }
    }

    pub(crate) fn is_default(self) -> bool {
        self == Self::DEFAULT
    }

    /// Its folder under `scoreboard/results/`: the default kind's is `results/` itself.
    pub(crate) fn results(self) -> &'static str {
        if self.is_default() { "" } else { self.name() }
    }

    pub(crate) fn heads(self) -> Heads {
        match self {
            Self::Flowchart | Self::State | Self::Architecture | Self::Requirement => Heads::Arrows,
            Self::Block => Heads::BlockArrows,
            Self::Sequence => Heads::Messages,
            Self::Class => Heads::Class,
            Self::Er | Self::Mindmap | Self::Journey | Self::Timeline | Self::Git | Self::Gantt => Heads::Uncounted,
        }
    }

    /// Whether vt-mermaid measures its drawings of this kind exactly, from their geometry.
    pub(crate) fn measured(self) -> bool {
        matches!(self, Self::Flowchart | Self::State | Self::Class | Self::Er | Self::Block | Self::Architecture | Self::Requirement)
    }

    /// How its crossings are counted: in an ER diagram a crow's foot draws its bars as `┼` across a line, a sequence
    /// diagram's messages are all level, a mindmap is a tree, whose branches never need to cross, and a user
    /// journey, a timeline or a gantt chart has no edges to cross.
    pub(crate) fn crossings(self) -> Crossings {
        match self {
            Self::Flowchart | Self::State | Self::Class | Self::Block | Self::Architecture | Self::Requirement | Self::Git => {
                Crossings::Glyphs
            }
            Self::Er => Crossings::JoinedAllRound,
            Self::Sequence | Self::Mindmap | Self::Journey | Self::Timeline | Self::Gantt => Crossings::Uncounted,
        }
    }

    /// A drawing's text with its markup gone; in a class diagram `<` and `>` hold a generic's type, in a requirement
    /// diagram the type of a box or a relation, so they are spaces, as the oracle's `~` are.
    pub(crate) fn shown(self, drawing: &str) -> String {
        match self {
            Self::Class | Self::Requirement => without_markup(&drawing.replace(['<', '>'], " ")),
            _ => without_markup(drawing),
        }
    }
}

/// How a kind's crossings are read from a drawing.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Crossings {
    /// Every `┼`-like glyph but those where a trunk parts or gathers.
    Glyphs,
    /// Only a `┼` lines join on its four sides.
    JoinedAllRound,
    /// None: no two edges of the kind can cross, so a `┼` is where two parts of the drawing meet, such as a lifeline and
    /// the frame of a loop.
    Uncounted,
}

/// Which glyphs end a line on a head, in any tool's drawing of a kind.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Heads {
    Arrows,
    /// Arrowheads but those a block arrow draws in its own sides, pointing out: no edge ends there.
    BlockArrows,
    /// Arrowheads, the half heads of half arrows and the `)` of an async message; no two messages share one.
    Messages,
    /// Arrowheads, then the triangles and diamonds class relations end on.
    Class,
    /// None: every tool draws an ER diagram's crow's foot its own way, a user journey, a timeline or a gantt chart
    /// has no edge, and mermaid draws a mindmap's branches and a git graph's links without a head.
    Uncounted,
}

impl Heads {
    pub(crate) fn glyphs(self) -> &'static str {
        match self {
            Self::Arrows | Self::BlockArrows => ARROWS,
            Self::Messages => "►▶▸▷→◄◀◂◁←▲▴△↑▼▾▽↓⇀⇁↼↽",
            Self::Class => "►▶▸▷→◄◀◂◁←▲▴△↑▼▾▽↓▵▹▻▿◃◅⬥⬦◆◇♦♢◊",
            Self::Uncounted => "",
        }
    }
}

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

/// Every diagram of `kind` the oracle accepted, by its path under `corpus/`.
pub(crate) fn read(results: &Path, kind: Kind) -> Result<BTreeMap<String, Expected>, Box<dyn Error>> {
    let json = fs::read_to_string(results)?;
    Ok(match kind {
        Kind::Flowchart => {
            serde_json::from_str::<Results<Case>>(&json)?.cases.into_iter().map(|(path, case)| (path, Expected::of(&case))).collect()
        }
        Kind::Sequence => serde_json::from_str::<Results<Sequence>>(&json)?
            .cases
            .into_iter()
            .map(|(path, case)| (path, Expected::of_sequence(&case)))
            .collect(),
        Kind::State => {
            serde_json::from_str::<Results<State>>(&json)?.cases.into_iter().map(|(path, case)| (path, Expected::of_state(&case))).collect()
        }
        Kind::Class => {
            serde_json::from_str::<Results<Class>>(&json)?.cases.into_iter().map(|(path, case)| (path, Expected::of_class(&case))).collect()
        }
        Kind::Er => {
            serde_json::from_str::<Results<Er>>(&json)?.cases.into_iter().map(|(path, case)| (path, Expected::of_er(&case))).collect()
        }
        Kind::Block => {
            serde_json::from_str::<Results<Block>>(&json)?.cases.into_iter().map(|(path, case)| (path, Expected::of_block(&case))).collect()
        }
        Kind::Architecture => serde_json::from_str::<Results<Architecture>>(&json)?
            .cases
            .into_iter()
            .map(|(path, case)| (path, Expected::of_architecture(&case)))
            .collect(),
        Kind::Requirement => serde_json::from_str::<Results<Requirement>>(&json)?
            .cases
            .into_iter()
            .map(|(path, case)| (path, Expected::of_requirement(&case)))
            .collect(),
        Kind::Mindmap => serde_json::from_str::<Results<Mindmap>>(&json)?
            .cases
            .into_iter()
            .map(|(path, case)| (path, Expected::of_mindmap(&case)))
            .collect(),
        Kind::Journey => serde_json::from_str::<Results<Journey>>(&json)?
            .cases
            .into_iter()
            .map(|(path, case)| (path, Expected::of_journey(&case)))
            .collect(),
        Kind::Timeline => serde_json::from_str::<Results<Timeline>>(&json)?
            .cases
            .into_iter()
            .map(|(path, case)| (path, Expected::of_timeline(&case)))
            .collect(),
        Kind::Git => {
            serde_json::from_str::<Results<Git>>(&json)?.cases.into_iter().map(|(path, case)| (path, Expected::of_git(&case))).collect()
        }
        Kind::Gantt => {
            serde_json::from_str::<Results<Gantt>>(&json)?.cases.into_iter().map(|(path, case)| (path, Expected::of_gantt(&case))).collect()
        }
    })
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
            node_labels: case.actors.iter().map(|actor| words(&actor.description)).filter(|words| !words.is_empty()).collect(),
            edge_labels: said.filter_map(|message| message.message.as_str()).map(words).filter(|words| !words.is_empty()).collect(),
            arrows: case.messages.iter().filter_map(|message| sequence_arrowheads(&message.kind)).sum(),
        }
    }

    /// A state's label and descriptions, a composite state's title and a note's text are node labels; each transition
    /// has an arrowhead, a note's link none.
    fn of_state(case: &State) -> Self {
        let labelled = case.nodes.iter().filter(|node| LABELLED_SHAPES.contains(&node.shape.as_deref().unwrap_or("-")));
        let texts = labelled.flat_map(|node| node.label.iter().chain(&node.description));
        Self {
            node_labels: texts.map(|text| words(text)).filter(|words| !words.is_empty()).collect(),
            edge_labels: case.edges.iter().map(|edge| words(&edge.label)).filter(|words| !words.is_empty()).collect(),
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
            edge_labels: case
                .relationships
                .iter()
                .map(|relationship| words(&relationship.role))
                .filter(|words| !words.is_empty())
                .collect(),
            arrows: 0,
        }
    }

    /// Each block's label, a composite's included, is a node label, a space showing none and a block arrow's
    /// `&nbsp;` padding a space, as mermaid shows it; an edge's label is an edge label, and each pointed end a head.
    fn of_block(case: &Block) -> Self {
        let mut blocks: Vec<&BlockNode> = case.blocks.iter().collect();
        let mut labels = Vec::new();
        while let Some(block) = blocks.pop() {
            if block.kind != "space" {
                labels.push(words(&block.label.replace("&nbsp;", " ")));
            }
            blocks.extend(&block.children);
        }
        Self {
            node_labels: labels.into_iter().filter(|words| !words.is_empty()).collect(),
            edge_labels: case.edges.iter().map(|edge| words(&edge.label)).filter(|words| !words.is_empty()).collect(),
            arrows: case.edges.iter().map(|edge| arrowheads(&edge.start) + arrowheads(&edge.end)).sum(),
        }
    }

    /// Each service's title, else its id, and each group's title are node labels, a junction showing none; an edge's
    /// title is an edge label, and each end with an arrow a head.
    fn of_architecture(case: &Architecture) -> Self {
        let services = case.services.iter().map(|service| service.title.as_deref().unwrap_or(&service.id));
        let groups = case.groups.iter().filter_map(|group| group.title.as_deref());
        Self {
            node_labels: services.chain(groups).map(words).filter(|words| !words.is_empty()).collect(),
            edge_labels: case.edges.iter().filter_map(|edge| edge.title.as_deref()).map(words).filter(|words| !words.is_empty()).collect(),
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
            node_labels: requirements.chain(elements).map(|text| words(text)).filter(|words| !words.is_empty()).collect(),
            edge_labels: case.relations.iter().map(|relation| words(&relation.kind)).collect(),
            arrows: case.relations.iter().filter(|relation| relation.kind != "contains").count(),
        }
    }

    /// Each topic's text is a node label, its icon left out as each tool draws or names it its own way; no head is counted.
    fn of_mindmap(case: &Mindmap) -> Self {
        Self {
            node_labels: case.topics.iter().map(|topic| words(&topic.text)).filter(|words| !words.is_empty()).collect(),
            edge_labels: Vec::new(),
            arrows: 0,
        }
    }

    /// Each task's name and the section it is in are node labels, each actor an edge label; no head is counted. A section
    /// without a task shows none, as mermaid draws none, and a score neither, as mermaid draws a face for it.
    fn of_journey(case: &Journey) -> Self {
        let texts: BTreeSet<&str> = case.tasks.iter().flat_map(|task| [task.section.as_str(), task.name.as_str()]).collect();
        let actors: BTreeSet<&str> = case.tasks.iter().flat_map(|task| &task.actors).map(String::as_str).collect();
        Self {
            node_labels: texts.into_iter().map(words).filter(|words| !words.is_empty()).collect(),
            edge_labels: actors.into_iter().map(words).filter(|words| !words.is_empty()).collect(),
            arrows: 0,
        }
    }

    /// Each section's title and each period are node labels, each event an edge label; no head is counted. Once there
    /// are sections, mermaid draws none of the periods written before the first.
    fn of_timeline(case: &Timeline) -> Self {
        let periods = case.periods.iter().filter(|period| case.sections.is_empty() || !period.section.is_empty());
        let texts = case.sections.iter().chain(periods.clone().map(|period| &period.text));
        let events = periods.flat_map(|period| &period.events);
        Self {
            node_labels: texts.map(String::as_str).map(words).filter(|words| !words.is_empty()).collect(),
            edge_labels: events.map(String::as_str).map(words).filter(|words| !words.is_empty()).collect(),
            arrows: 0,
        }
    }

    /// Each branch's name, each commit id written in the source and each tag are node labels; an id mermaid generates is
    /// random, so it shows none.
    fn of_git(case: &Git) -> Self {
        let ids = case.commits.iter().map(|commit| &commit.id).filter(|id| !is_generated_id(id));
        let tags = case.commits.iter().flat_map(|commit| &commit.tags);
        let texts = case.branches.iter().chain(ids).chain(tags);
        Self {
            node_labels: texts.map(String::as_str).map(words).filter(|words| !words.is_empty()).collect(),
            edge_labels: Vec::new(),
            arrows: 0,
        }
    }

    /// Each section's title and each task's name are node labels; no head is counted.
    fn of_gantt(case: &Gantt) -> Self {
        let texts = case.sections.iter().chain(case.tasks.iter().map(|task| &task.name));
        Self {
            node_labels: texts.map(String::as_str).map(words).filter(|words| !words.is_empty()).collect(),
            edge_labels: Vec::new(),
            arrows: 0,
        }
    }

    /// Each node's text is a label but for a shape mermaid draws bare, and each edge's text; each pointed end is a head.
    fn of(case: &Case) -> Self {
        let labelled = case.nodes.iter().filter(|node| !node.shape.as_deref().is_some_and(|shape| BARE_SHAPES.contains(&shape)));
        Self {
            node_labels: labelled.map(|node| words(&node.text)).filter(|words| !words.is_empty()).collect(),
            edge_labels: case.edges.iter().map(|edge| words(&edge.text)).filter(|words| !words.is_empty()).collect(),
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

const BREAKS: [&str; 3] = ["<br>", "<br/>", "<br />"];

/// The words a label shows once its markup is gone, the oracle's escaped characters read back; a Font Awesome icon
/// (`fa:fa-car`) is no word, as mermaid draws an icon there.
fn words(label: &str) -> Vec<String> {
    let text = without_markup(label);
    let text = text.replace("&amp;", "&").replace("&lt;", "<").replace("&gt;", ">").replace("&quot;", "\"").replace("&#39;", "'");
    text.split_whitespace().filter(|word| !is_icon(word)).map(str::to_owned).collect()
}

fn is_icon(word: &str) -> bool {
    let prefix = word.strip_prefix("fa").map(|rest| rest.strip_prefix(['b', 'k', 'l', 'r', 's']).unwrap_or(rest));
    prefix.and_then(|rest| rest.strip_prefix(":fa-")).is_some_and(|name| !name.is_empty())
}

/// Text with its markup gone, the same for the oracle's labels and every tool's drawing: `<br>` in any spelling
/// becomes a space, tags go, and so do markdown emphasis and backticks.
fn without_markup(text: &str) -> String {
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

    const README: &str = include_str!("README.md");

    fn kinds_but_default() -> impl Iterator<Item = Kind> {
        Kind::ALL.into_iter().filter(|kind| !kind.is_default())
    }

    #[test]
    fn the_readme_has_a_row_per_kind_in_what_each_kind_counts() {
        for kind in Kind::ALL {
            let row = format!("| {} | [`{}.json`]", kind.heading(), kind.name());
            assert!(README.contains(&row), "no row starting {row}");
        }
    }

    #[test]
    fn the_readme_lists_every_kind_but_the_default_under_the_kind_option() {
        let option = README.lines().find(|line| line.starts_with("| `--kind <kind>`")).unwrap();
        for kind in kinds_but_default() {
            assert!(option.contains(&format!("`{}`", kind.name())), "--kind lists no {}", kind.name());
        }
    }

    #[test]
    fn the_readme_links_the_summary_of_every_kind_but_the_default() {
        for kind in kinds_but_default() {
            let link = format!("[`{}`](results/{}/summary.md)", kind.name(), kind.results());
            assert!(README.contains(&link), "no link {link}");
        }
    }

    #[test]
    fn a_label_loses_its_markup_and_keeps_its_words() {
        assert_eq!(words("`The **cat**`<br>in &amp; <strong>out</strong>"), ["The", "cat", "in", "&", "out"]);
    }

    #[test]
    fn underscores_go_as_markdown_emphasis_does() {
        assert_eq!(words("_a_ __b__ snake_case"), ["a", "b", "snakecase"]);
    }

    #[test]
    fn a_flowchart_shape_mermaid_draws_bare_expects_no_label() {
        let node = |shape: Option<&str>| Node { text: "Go".to_owned(), shape: shape.map(str::to_owned) };
        let case = Case { nodes: vec![node(Some("fork")), node(Some("rect")), node(None)], edges: Vec::new() };

        assert_eq!(Expected::of(&case).node_labels, [["Go"], ["Go"]]);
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
    fn a_requirement_drawing_keeps_the_types_written_between_angle_brackets() {
        assert_eq!(words(&Kind::Requirement.shown("<<contains>> <<Design Constraint>>")), ["contains", "Design", "Constraint"]);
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
