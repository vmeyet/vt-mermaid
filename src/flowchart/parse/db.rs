//! Mermaid's flowchart db (`flowDb.ts`): what each statement adds to the flowchart, merges into it or refuses.

use std::collections::{BTreeSet, HashMap, HashSet};

use super::link::Link;
use super::prepare::Config;
use super::shapes::SHAPES;
use super::{Direction, Invalid, Limits, is_space};
use crate::error::Error;
use crate::markup::Markup;
use crate::source::entity;
use crate::source::grid::{self, COORDINATES};
use crate::source::url::{self, Url};
use crate::source::yaml::{self, Block, Value};
use crate::style::{self, Classes, Declarations, Style};

/// A flowchart as mermaid's db holds it once the source is read.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(in crate::flowchart) struct Flowchart {
    pub(in crate::flowchart) direction: Direction,
    /// In the order the source first names them.
    pub(in crate::flowchart) nodes: Vec<Node>,
    pub(in crate::flowchart) edges: Vec<Edge>,
    /// In the order they close: a nested subgraph comes before the one holding it.
    pub(in crate::flowchart) subgraphs: Vec<Subgraph>,
    pub(in crate::flowchart) classes: Classes,
    /// `linkStyle default`: under each edge's own `linkStyle`.
    pub(in crate::flowchart) default_link: Declarations,
}

impl Flowchart {
    /// A subgraph's style, without `classDef default`: once a node of its id is named, as a link or a `style` does, the
    /// node's classes and `style` replace its own classes, as in mermaid.
    pub(in crate::flowchart) fn subgraph_style(&self, subgraph: &Subgraph) -> Style {
        match self.nodes.iter().find(|node| node.id == subgraph.id) {
            Some(node) => self.classes.style_without_default(&node.classes, node.own),
            None => self.classes.style_without_default(&subgraph.classes, Declarations::default()),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(in crate::flowchart) struct Node {
    pub(in crate::flowchart) id: String,
    pub(in crate::flowchart) text: Text,
    /// Mermaid's name for it: `square`, `round`, `diamond`… from brackets, any of [`SHAPES`] from a block.
    pub(in crate::flowchart) shape: Option<String>,
    /// Its `style` statements, the later over the earlier.
    pub(in crate::flowchart) own: Declarations,
    pub(in crate::flowchart) classes: Vec<String>,
    /// The URL its last `click` links it to, if mermaid keeps it.
    pub(in crate::flowchart) url: Option<Url>,
}

/// A label as written, entities still marked, and how mermaid reads it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(in crate::flowchart) struct Text {
    pub(in crate::flowchart) value: String,
    pub(in crate::flowchart) kind: TextKind,
}

impl Text {
    /// The label as mermaid shows it, entities decoded.
    pub(in crate::flowchart) fn shown(&self) -> String {
        entity::decoded(&self.value)
    }

    /// An HTML label: its tags emphasize, and so does Markdown in a Markdown string.
    pub(in crate::flowchart) fn markup(&self) -> Markup {
        if self.kind == TextKind::Markdown { Markup::TagsAndMarkdown } else { Markup::Tags }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(in crate::flowchart) enum TextKind {
    Text,
    String,
    Markdown,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(in crate::flowchart) struct Edge {
    pub(in crate::flowchart) start: String,
    pub(in crate::flowchart) end: String,
    pub(in crate::flowchart) link: Link,
    pub(in crate::flowchart) text: Text,
    /// Its last `linkStyle`.
    pub(in crate::flowchart) own: Declarations,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(in crate::flowchart) struct Subgraph {
    pub(in crate::flowchart) id: String,
    pub(in crate::flowchart) title: Text,
    /// Its own nodes and the ids of the subgraphs right inside it, each in one subgraph only.
    pub(in crate::flowchart) nodes: Vec<String>,
    pub(in crate::flowchart) direction: Option<Direction>,
    /// How many subgraphs the source opens before it.
    pub(in crate::flowchart) opened: usize,
    /// The classes given to its id once it closes.
    pub(in crate::flowchart) classes: Vec<String>,
}

/// What a statement in a subgraph's body adds to its list of nodes, as the grammar returns it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum Item {
    Nodes(Vec<String>),
    /// A subgraph's id, or a token the grammar hands on as it is, a lone `;` or an accessibility title.
    Name(String),
    Direction(Direction),
}

/// A link statement's link, text and id.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct LinkData {
    pub(super) link: Link,
    pub(super) text: Option<Text>,
    pub(super) id: Option<String>,
}

/// A subgraph's header: its id and title are one text when it has no `[title]`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Header {
    pub(super) id: Text,
    pub(super) title: Option<Text>,
    pub(super) opened: usize,
}

/// A `linkStyle` target.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum Position {
    Default,
    /// The index as written: mermaid looks it up as a property name, so `01` names no edge.
    Index(String),
}

#[derive(Debug)]
pub(super) struct Db {
    limits: Limits,
    direction: Direction,
    nodes: Vec<Node>,
    node_index: HashMap<String, usize>,
    edges: Vec<Edge>,
    edge_ids: HashSet<String>,
    subgraphs: Vec<Subgraph>,
    classes: Classes,
    default_link: Declarations,
    untitled: usize,
    config: Config,
    /// On a grid, each id whose last `row` or `column` is no coordinate, and which of the two it is.
    misplaced: BTreeSet<(String, &'static str)>,
}

impl Db {
    pub(super) fn new(limits: Limits, config: Config) -> Self {
        Self {
            limits,
            direction: Direction::TB,
            nodes: Vec::new(),
            node_index: HashMap::new(),
            edges: Vec::new(),
            edge_ids: HashSet::new(),
            subgraphs: Vec::new(),
            classes: Classes::default(),
            default_link: Declarations::default(),
            untitled: 0,
            config,
            misplaced: BTreeSet::new(),
        }
    }

    /// `validate`: every node and subgraph stands on whole rows and columns when the layout is a grid.
    pub(super) fn check_places(&self) -> Result<(), Error> {
        match self.misplaced.first() {
            Some((id, coordinate)) => Err(Invalid::Place { id: id.clone(), coordinate }.into()),
            None => Ok(()),
        }
    }

    pub(super) fn into_flowchart(self) -> Flowchart {
        Flowchart {
            direction: self.direction,
            nodes: self.nodes,
            edges: self.edges,
            subgraphs: self.subgraphs,
            classes: self.classes,
            default_link: self.default_link,
        }
    }

    pub(super) fn set_direction(&mut self, direction: Direction) {
        self.direction = direction;
    }

    /// `addVertex`: a node is created the first time it is named, then given what each later mention adds; a block
    /// naming a subgraph or an edge goes to it instead.
    pub(super) fn add_vertex(&mut self, id: &str, text: Option<Text>, shape: Option<&str>, block: Option<&str>) -> Result<(), Error> {
        if id.trim_matches(is_space).is_empty() {
            return Ok(());
        }
        let block = block.map(|block| yaml::read(block).map_err(|_malformed| Invalid::ShapeData)).transpose()?;
        if self.edge_ids.contains(id) {
            return Ok(());
        }
        if let Some(block) = &block
            && self.config.on_grid
        {
            self.note_misplaced(id, block);
        }
        if block.is_some() && self.subgraphs.iter().any(|subgraph| subgraph.id == id) {
            return Ok(());
        }
        let index = self.node(id)?;
        let node = &mut self.nodes[index];
        if let Some(text) = text {
            node.text = Text { value: unquoted(text.value.trim_matches(is_space)), kind: text.kind };
        }
        if let Some(shape) = shape {
            node.shape = Some(shape.to_owned());
        }
        if let Some(block) = block {
            with_block(node, &block)?;
        }
        Ok(())
    }

    /// The `row` and `column` a block gives a node or a subgraph on a grid, each over the one before.
    fn note_misplaced(&mut self, id: &str, block: &Block) {
        for coordinate in COORDINATES {
            let Some(value) = block.written(coordinate) else { continue };
            let place = (id.to_owned(), coordinate);
            if grid::is_coordinate(value) {
                self.misplaced.remove(&place);
            } else {
                self.misplaced.insert(place);
            }
        }
    }

    /// `style A …`: the node is created if it is new.
    pub(super) fn add_styles(&mut self, id: &str, written: &str) -> Result<(), Error> {
        let declarations = Declarations::read(written)?;
        if id.trim_matches(is_space).is_empty() || self.edge_ids.contains(id) {
            return Ok(());
        }
        let index = self.node(id)?;
        let node = &mut self.nodes[index];
        node.own = node.own.then(declarations);
        Ok(())
    }

    fn node(&mut self, id: &str) -> Result<usize, Error> {
        if let Some(&index) = self.node_index.get(id) {
            return Ok(index);
        }
        self.check_nodes(1)?;
        let text = Text { value: id.to_owned(), kind: TextKind::Text };
        self.nodes.push(Node { id: id.to_owned(), text, shape: None, own: Declarations::default(), classes: Vec::new(), url: None });
        self.node_index.insert(id.to_owned(), self.nodes.len() - 1);
        Ok(self.nodes.len() - 1)
    }

    fn check_nodes(&self, more: usize) -> Result<(), Error> {
        let nodes = self.nodes.len() + self.subgraphs.len() + more;
        if nodes > self.limits.nodes { Err(Error::TooManyNodes { nodes }) } else { Ok(()) }
    }

    /// `addLink`: an edge from every start to every end; only the last start's edge to the first end takes the id.
    pub(super) fn add_link(&mut self, starts: &[String], ends: &[String], data: &LinkData) -> Result<(), Error> {
        let edges = self.edges.len().saturating_add(starts.len().saturating_mul(ends.len()));
        if edges > self.limits.edges {
            return Err(Error::TooManyEdges { edges });
        }
        let (last_start, first_end) = (starts.last(), ends.first());
        for start in starts {
            for end in ends {
                let id = data.id.as_deref().filter(|_| Some(start) == last_start && Some(end) == first_end);
                self.add_edge(start, end, data, id);
            }
        }
        Ok(())
    }

    fn add_edge(&mut self, start: &str, end: &str, data: &LinkData, id: Option<&str>) {
        let text = data.text.as_ref().map_or(Text { value: String::new(), kind: TextKind::Text }, |text| Text {
            value: unquoted(text.value.trim_matches(is_space)),
            kind: text.kind,
        });
        let id = if let Some(id) = id.filter(|id| !self.edge_ids.contains(*id)) {
            id.to_owned()
        } else {
            let same_ends = self.edges.iter().filter(|edge| edge.start == start && edge.end == end).count();
            format!("L_{start}_{end}_{}", if same_ends == 0 { 0 } else { same_ends + 1 })
        };
        self.edge_ids.insert(id);
        self.edges.push(Edge { start: start.to_owned(), end: end.to_owned(), link: data.link, text, own: Declarations::default() });
    }

    /// `updateLink`: an index must name an edge already read, and `default` styles every edge under its own styles.
    pub(super) fn style_links(&mut self, positions: &[Position], written: &str) -> Result<(), Error> {
        style::check_styled_ids(positions.len())?;
        let declarations = Declarations::read(written)?;
        for position in positions {
            match position {
                Position::Default => self.default_link = declarations,
                Position::Index(written) => {
                    let index = self.edge_index(written)?;
                    self.edges[index].own = declarations;
                }
            }
        }
        Ok(())
    }

    /// `updateLinkInterpolate`: an index must name an edge already read; the curve draws nothing here.
    pub(super) fn interpolate_links(&self, positions: &[Position]) -> Result<(), Error> {
        style::check_styled_ids(positions.len())?;
        for position in positions {
            if let Position::Index(written) = position {
                self.edge_index(written)?;
            }
        }
        Ok(())
    }

    /// The edge a `linkStyle` index names: mermaid looks it up as a property name, so `01` names no edge.
    fn edge_index(&self, written: &str) -> Result<usize, Error> {
        let index = written.parse::<usize>().ok().filter(|index| index.to_string() == written && *index < self.edges.len());
        index.ok_or_else(|| Invalid::LinkStyle { index: written.to_owned() }.into())
    }

    /// `addClass`: each comma-separated id gets the styles, an escaped comma read as a comma.
    pub(super) fn add_class(&mut self, ids: &str, written: &str) -> Result<(), Error> {
        let declarations = Declarations::read(&written.replace("\\,", ","))?;
        style::split_styled_ids(ids)?.try_for_each(|id| self.classes.define(id, declarations))
    }

    /// `setClass`: each comma-separated id gives the class to the node and to the closed subgraph it names.
    pub(super) fn set_class(&mut self, ids: &str, class: &str) -> Result<(), Error> {
        for id in style::split_styled_ids(ids)? {
            let node = self.node_index.get(id).map(|&index| &mut self.nodes[index].classes);
            let subgraph = self.subgraphs.iter_mut().find(|subgraph| subgraph.id == id).map(|subgraph| &mut subgraph.classes);
            for classes in node.into_iter().chain(subgraph) {
                style::check_node_classes(classes.len() + 1)?;
                classes.push(class.to_owned());
            }
        }
        Ok(())
    }

    /// `setLink`: each comma-separated node named before links to the URL; a URL mermaid blanks unlinks it.
    pub(super) fn set_url(&mut self, ids: &str, written: &str) -> Result<(), Error> {
        let url = url::kept(written)?;
        for id in ids.split(',') {
            if let Some(&index) = self.node_index.get(id) {
                self.nodes[index].url.clone_from(&url);
            }
        }
        Ok(())
    }

    pub(super) fn check_subgraph(&self) -> Result<(), Error> {
        self.check_nodes(1)
    }

    /// `addSubGraph`: an id with a space in a header without `[title]` is no id; a node another subgraph already holds
    /// stays there; a repeated id adds its nodes to the first.
    pub(super) fn add_subgraph(&mut self, header: Header, items: Vec<Item>) -> Result<String, Error> {
        self.check_subgraph()?;
        let (nodes, direction) = listed(items);
        let direction = direction.or(self.config.inherits_direction.then_some(self.direction));
        let id = if header.title.is_none() && header.id.value.contains(is_space) {
            format!("subGraph{}", self.untitled)
        } else {
            header.id.value.trim_matches(is_space).to_owned()
        };
        let title = header.title.unwrap_or(header.id);
        self.untitled += 1;
        let kept: Vec<String> = nodes
            .into_iter()
            .filter(|node| !self.subgraphs.iter().any(|subgraph| subgraph.nodes.contains(node)))
            .filter(|node| *node != id)
            .collect();
        if let Some(existing) = self.subgraphs.iter_mut().find(|subgraph| subgraph.id == id) {
            existing.nodes.extend(kept);
        } else {
            let title = Text { value: title.value.trim_matches(is_space).to_owned(), kind: title.kind };
            self.subgraphs.push(Subgraph { id: id.clone(), title, nodes: kept, direction, opened: header.opened, classes: Vec::new() });
        }
        Ok(id)
    }
}

/// A node's block: its shape, checked; its label, and an icon or image without a label leaves the node unnamed.
fn with_block(node: &mut Node, block: &Block) -> Result<(), Error> {
    let get = |key: &str| block.given(key);
    if let Some(shape) = get("shape") {
        let Value::Text(name) = shape else { return Err(Invalid::Shape { name: format!("{shape:?}") }.into()) };
        if !SHAPES.contains(&name.as_str()) {
            return Err(Invalid::Shape { name: name.clone() }.into());
        }
        node.shape = Some(name.clone());
    }
    let label = get("label").and_then(Value::text);
    if let Some(label) = &label {
        let kind = match get("labelType").and_then(Value::text).as_deref() {
            Some("string") => TextKind::String,
            Some("text") => TextKind::Text,
            _ => TextKind::Markdown,
        };
        node.text = Text { value: label.clone(), kind };
    }
    let unlabelled = label.as_deref().is_none_or(|label| label.trim_matches(is_space).is_empty());
    if (get("icon").is_some() || get("img").is_some()) && unlabelled && node.text.value == node.id {
        node.text.value = String::new();
    }
    Ok(())
}

/// A text wholly inside quotes loses them.
fn unquoted(text: &str) -> String {
    match text.strip_prefix('"') {
        Some(inner) if text.ends_with('"') => inner.strip_suffix('"').unwrap_or_default().to_owned(),
        _ => text.to_owned(),
    }
}

/// The nodes a subgraph's body lists, each once and none blank, and the last direction it names.
fn listed(items: Vec<Item>) -> (Vec<String>, Option<Direction>) {
    let mut nodes: Vec<String> = Vec::new();
    let mut seen = HashSet::new();
    let mut direction = None;
    for item in items {
        let names = match item {
            Item::Nodes(names) => names,
            Item::Name(name) => vec![name],
            Item::Direction(named) => {
                direction = Some(named);
                continue;
            }
        };
        nodes.extend(names.into_iter().filter(|name| !name.trim_matches(is_space).is_empty() && seen.insert(name.clone())));
    }
    (nodes, direction)
}

#[cfg(test)]
mod tests {
    use super::super::link;
    use super::*;

    const LIMITS: Limits = Limits { nodes: 10, edges: 10 };

    fn text(value: &str) -> Text {
        Text { value: value.to_owned(), kind: TextKind::String }
    }

    fn arrow() -> LinkData {
        LinkData { link: link::read("-->", None), text: None, id: None }
    }

    fn names(values: &[&str]) -> Vec<String> {
        values.iter().map(|value| (*value).to_owned()).collect()
    }

    #[test]
    fn a_node_is_created_once_and_keeps_what_each_mention_adds() {
        let mut db = Db::new(LIMITS, Config::default());

        db.add_vertex("A", None, None, None).unwrap();
        db.add_vertex("A", Some(text(" \"Hello\" ")), Some("round"), None).unwrap();
        db.add_vertex("A", None, None, None).unwrap();

        let flowchart = db.into_flowchart();
        assert_eq!(flowchart.nodes.len(), 1);
        assert_eq!((flowchart.nodes[0].text.value.as_str(), flowchart.nodes[0].shape.as_deref()), ("Hello", Some("round")));
    }

    #[test]
    fn a_link_makes_an_edge_from_every_start_to_every_end_and_one_takes_its_id() {
        let mut db = Db::new(LIMITS, Config::default());
        let data = LinkData { id: Some("e1".to_owned()), ..arrow() };

        db.add_link(&names(&["A", "B"]), &names(&["C", "D"]), &data).unwrap();
        db.add_vertex("e1", None, None, None).unwrap();

        let flowchart = db.into_flowchart();
        let ends: Vec<(&str, &str)> = flowchart.edges.iter().map(|edge| (edge.start.as_str(), edge.end.as_str())).collect();
        assert_eq!(ends, [("A", "C"), ("A", "D"), ("B", "C"), ("B", "D")]);
        assert!(flowchart.nodes.is_empty(), "an edge's id names no node");
    }

    #[test]
    fn edges_over_the_limit_are_refused_before_they_are_made() {
        let mut db = Db::new(LIMITS, Config::default());

        assert_eq!(db.add_link(&names(&["A", "B", "C"]), &names(&["D", "E", "F", "G"]), &arrow()), Err(Error::TooManyEdges { edges: 12 }));
        assert_eq!(db.into_flowchart().edges, []);
    }

    #[test]
    fn a_subgraph_keeps_only_the_nodes_no_earlier_subgraph_holds() {
        let mut db = Db::new(LIMITS, Config::default());
        let header = |id: &str| Header { id: Text { value: id.to_owned(), kind: TextKind::Text }, title: None, opened: 0 };

        db.add_subgraph(header("one"), vec![Item::Nodes(names(&["B", "A"]))]).unwrap();
        db.add_subgraph(header("two"), vec![Item::Nodes(names(&["A", "C"])), Item::Name(";".to_owned()), Item::Name("\n".to_owned())])
            .unwrap();
        db.add_subgraph(header("one"), vec![Item::Nodes(names(&["D"]))]).unwrap();
        db.add_subgraph(header("has space"), Vec::new()).unwrap();

        let subgraphs: Vec<(String, Vec<String>)> =
            db.into_flowchart().subgraphs.into_iter().map(|subgraph| (subgraph.id, subgraph.nodes)).collect();
        assert_eq!(
            subgraphs,
            [("one".to_owned(), names(&["B", "A", "D"])), ("two".to_owned(), names(&["C", ";"])), ("subGraph3".to_owned(), Vec::new())]
        );
    }

    #[test]
    fn a_link_style_must_name_an_edge_as_written() {
        let mut db = Db::new(LIMITS, Config::default());
        db.add_link(&names(&["A"]), &names(&["B"]), &arrow()).unwrap();

        assert_eq!(db.style_links(&[Position::Index("0".to_owned()), Position::Default], ""), Ok(()));
        assert!(db.style_links(&[Position::Index("1".to_owned())], "").is_err());
        assert!(db.style_links(&[Position::Index("00".to_owned())], "").is_err());
        assert!(db.interpolate_links(&[Position::Index("1".to_owned())]).is_err());
    }

    #[test]
    fn a_default_link_style_is_kept_apart_and_an_interpolation_leaves_an_edges_style() {
        let mut db = Db::new(LIMITS, Config::default());
        db.add_link(&names(&["A"]), &names(&["B"]), &arrow()).unwrap();

        db.style_links(&[Position::Default], "stroke:#0f0").unwrap();
        db.style_links(&[Position::Index("0".to_owned())], "color:#f00").unwrap();
        db.interpolate_links(&[Position::Index("0".to_owned()), Position::Default]).unwrap();

        let flowchart = db.into_flowchart();
        assert_eq!((flowchart.default_link, flowchart.edges[0].own), (declarations("stroke:#0f0"), declarations("color:#f00")));
    }

    #[test]
    fn a_subgraph_takes_its_last_direction_or_with_inherit_dir_the_flowcharts() {
        let header = Header { id: Text { value: "one".to_owned(), kind: TextKind::Text }, title: None, opened: 0 };
        let directions = |inherits: bool, items: Vec<Item>| {
            let mut db = Db::new(LIMITS, Config { inherits_direction: inherits, ..Config::default() });
            db.set_direction(Direction::LR);
            db.add_subgraph(header.clone(), items).unwrap();
            db.into_flowchart().subgraphs[0].direction
        };

        assert_eq!(directions(false, vec![Item::Direction(Direction::BT), Item::Direction(Direction::RL)]), Some(Direction::RL));
        assert_eq!(directions(false, Vec::new()), None);
        assert_eq!(directions(true, Vec::new()), Some(Direction::LR));
    }

    fn declarations(written: &str) -> Declarations {
        Declarations::read(written).unwrap()
    }

    #[test]
    fn styles_and_classes_are_kept() {
        let mut db = Db::new(LIMITS, Config::default());

        db.add_styles("A", "fill:#f00").unwrap();
        db.add_styles("A", "stroke:#0f0").unwrap();
        db.add_class("hot,cold", "fill:rgb(0\\,0\\,255)").unwrap();
        db.set_class("A,B", "hot").unwrap();

        let flowchart = db.into_flowchart();
        assert_eq!(
            (flowchart.nodes[0].own, flowchart.nodes[0].classes.as_slice()),
            (declarations("fill:#f00,stroke:#0f0"), names(&["hot"]).as_slice())
        );
        assert_eq!(flowchart.classes.style(["cold"], Declarations::default()), declarations("fill:#00f").style());
    }

    #[test]
    fn a_class_defined_for_an_id_listed_again_is_read_once_and_merged() {
        let mut db = Db::new(LIMITS, Config::default());
        let repeated = vec!["x"; crate::error::MAX_STYLED_IDS].join(",");

        db.add_class(&repeated, "fill:#f00").unwrap();
        db.add_class("x", "stroke:#0f0").unwrap();

        let classes = db.into_flowchart().classes;
        assert_eq!(classes.style(["x"], Declarations::default()), declarations("fill:#f00,stroke:#0f0").style());
    }

    #[test]
    fn a_node_given_one_class_too_many_is_refused() {
        let mut db = Db::new(LIMITS, Config::default());
        db.add_vertex("A", None, None, None).unwrap();
        let repeated = vec!["A"; crate::error::MAX_NODE_CLASSES].join(",");

        db.set_class(&repeated, "hot").unwrap();

        assert_eq!(db.set_class("A", "hot"), Err(Error::TooManyNodeClasses { classes: crate::error::MAX_NODE_CLASSES + 1 }));
    }

    fn with_subgraph(id: &str) -> Db {
        let mut db = Db::new(LIMITS, Config::default());
        db.add_class("hot", "stroke:#f00").unwrap();
        db.add_class("cold", "stroke:#00f,color:#000").unwrap();
        db.add_class("default", "color:#0f0").unwrap();
        db.add_subgraph(Header { id: text(id), title: None, opened: 0 }, Vec::new()).unwrap();
        db
    }

    fn subgraph_style(db: Db) -> Style {
        let flowchart = db.into_flowchart();
        flowchart.subgraph_style(&flowchart.subgraphs[0])
    }

    #[test]
    fn a_subgraph_takes_its_classes_in_turn_and_no_default_one() {
        let mut db = with_subgraph("S");
        assert_eq!(subgraph_style(with_subgraph("S")), Style::default());

        db.set_class("S", "cold").unwrap();
        db.set_class("S", "hot").unwrap();

        assert_eq!(subgraph_style(db), declarations("stroke:#f00,color:#000").style());
    }

    #[test]
    fn a_class_given_before_the_subgraph_closes_is_lost() {
        let mut db = Db::new(LIMITS, Config::default());
        db.add_class("hot", "stroke:#f00").unwrap();

        db.set_class("S", "hot").unwrap();
        db.add_subgraph(Header { id: text("S"), title: None, opened: 0 }, Vec::new()).unwrap();

        assert_eq!(subgraph_style(db), Style::default());
    }

    #[test]
    fn a_subgraph_named_as_a_node_takes_the_node_s_classes_and_style_instead() {
        let mut db = with_subgraph("S");

        db.set_class("S", "cold").unwrap();
        db.add_styles("S", "stroke-dasharray:3").unwrap();
        db.set_class("S", "hot").unwrap();

        assert_eq!(subgraph_style(db), declarations("stroke:#f00,stroke-dasharray:3").style());
    }

    #[test]
    fn a_subgraph_given_one_class_too_many_is_refused() {
        let mut db = with_subgraph("S");
        let repeated = vec!["S"; crate::error::MAX_NODE_CLASSES].join(",");

        db.set_class(&repeated, "hot").unwrap();

        assert_eq!(db.set_class("S", "hot"), Err(Error::TooManyNodeClasses { classes: crate::error::MAX_NODE_CLASSES + 1 }));
    }

    #[test]
    fn a_block_sets_the_shape_and_label_and_refuses_an_unknown_shape() {
        let mut db = Db::new(LIMITS, Config::default());

        db.add_vertex("A", None, None, Some(" shape: hex, label: Six ")).unwrap();
        db.add_vertex("B", None, None, Some(" icon: 'fa:user' ")).unwrap();

        assert!(db.add_vertex("C", None, None, Some(" shape: Hex ")).is_err());
        let nodes = db.into_flowchart().nodes;
        assert_eq!((nodes[0].shape.as_deref(), nodes[0].text.value.as_str(), nodes[0].text.kind), (Some("hex"), "Six", TextKind::Markdown));
        assert_eq!(nodes[1].text.value, "");
    }
}
