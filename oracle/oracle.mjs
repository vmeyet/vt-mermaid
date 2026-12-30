// Parses every corpus input with mermaid and writes what it accepts (level A) and, for flowchart, sequence, state,
// class, er, block, architecture, timeline, git, gantt, requirement, mindmap, journey and pie, the diagram db (level B)
// to oracle/results/. It only parses: nothing is rendered, fetched or written elsewhere.
// Usage: node oracle/oracle.mjs <corpus-dir> <results-dir>
import { mkdirSync, readFileSync, readdirSync, writeFileSync } from 'node:fs';
import { join } from 'node:path';
import { detectedType, mermaid, version } from './mermaid.mjs';

const LONGEST_ERROR = 300;

const [corpus, results] = process.argv.slice(2);
if (!corpus || !results) {
  console.error('usage: node oracle/oracle.mjs <corpus-dir> <results-dir>');
  process.exit(2);
}

const MEANINGS = {
  flowchart: flowchartMeaning,
  sequence: sequenceMeaning,
  state: stateMeaning,
  class: classMeaning,
  er: erMeaning,
  block: blockMeaning,
  architecture: architectureMeaning,
  timeline: timelineMeaning,
  git: gitMeaning,
  gantt: ganttMeaning,
  requirement: requirementMeaning,
  mindmap: mindmapMeaning,
  journey: journeyMeaning,
  pie: pieMeaning,
};
const parse = {};
const meanings = Object.fromEntries(Object.keys(MEANINGS).map((kind) => [kind, {}]));
for (const path of corpusFiles()) {
  const text = readFileSync(join(corpus, path), 'utf8');
  const result = await parseCase(text);
  const kind = path.split('/')[0];
  parse[path] = result;
  if (result.accepted && MEANINGS[kind]) meanings[kind][path] = await meaningOf(text, MEANINGS[kind]);
}

mkdirSync(results, { recursive: true });
writeJson('parse.json', { mermaid: version, cases: parse });
for (const [kind, cases] of Object.entries(meanings)) writeJson(`${kind}.json`, { mermaid: version, cases });
console.log(`${Object.keys(parse).length} cases, ${Object.values(parse).filter((r) => r.accepted).length} accepted`);

async function parseCase(text) {
  try {
    const { diagramType } = await mermaid.parse(text);
    return { accepted: true, kind: diagramType };
  } catch (error) {
    return { accepted: false, kind: detectedType(text), error: summary(error) };
  }
}

// A second parse: mermaid.parse applies front matter and directives but returns no db.
async function meaningOf(text, meaning) {
  try {
    const { db } = await mermaid.mermaidAPI.getDiagramFromText(text);
    return meaning(db);
  } catch (error) {
    return { error: summary(error) };
  }
}

function flowchartMeaning(db) {
  return {
    direction: db.getDirection(),
    nodes: [...db.getVertices().values()].map(({ id, text, type, labelType, classes, styles }) => ({
      id,
      text,
      shape: type ?? null,
      labelType,
      given: unclicked(classes),
      styles: css(styles),
    })),
    edges: db.getEdges().map(({ start, end, type, stroke, length, text, labelType }) => ({ start, end, type, stroke, length, text, labelType })),
    subgraphs: db.getSubGraphs().map(({ id, title, nodes, dir, classes }) => ({ id, title, nodes, dir: dir ?? null, given: unclicked(classes) })),
    styleClasses: definitions(db.getClasses()),
  };
}

function sequenceMeaning(db) {
  const lineTypes = Object.fromEntries(Object.entries(db.LINETYPE).map(([name, value]) => [value, name]));
  const placements = Object.fromEntries(Object.entries(db.PLACEMENT).map(([name, value]) => [value, name]));
  return {
    actors: [...db.getActors().entries()].map(([id, { name, description, type, box }]) => ({ id, name, description, type, box: box?.name ?? null })),
    messages: db.getMessages().map(({ from, to, message, type, placement, activate }) => ({
      from: from ?? null,
      to: to ?? null,
      message: message ?? null,
      type: lineTypes[type] ?? type ?? null,
      placement: placements[placement] ?? null,
      activate: activate ?? false,
    })),
    boxes: db.getBoxes().map(({ name, actorKeys }) => ({ name: name ?? null, actors: actorKeys })),
  };
}

// A random id mermaid's `generateId` gives, or any other `generatedId` matches, renamed `id-<n>` wherever it appears,
// in the order it appears, so a run is deterministic.
function stableIds(generatedId = /\bid-[0-9a-z]+-\d+/g) {
  const generated = new Map();
  return (text) =>
    text?.replace(generatedId, (id) => {
      if (!generated.has(id)) generated.set(id, `id-${generated.size + 1}`);
      return generated.get(id);
    }) ?? null;
}

// The nodes and edges mermaid's state renderer is handed. The region after a composite's last `--` gets a random id.
function stateMeaning(db) {
  const { nodes, edges, direction } = db.getData();
  const stable = stableIds();
  return {
    direction,
    nodes: nodes.map(({ id, shape, label, description, parentId, isGroup, dir, position, cssClasses, cssStyles }) => ({
      id: stable(id),
      shape,
      label: typeof label === 'string' ? stable(label) : null,
      description: Array.isArray(description) ? description : [],
      parent: stable(parentId),
      group: isGroup ?? false,
      dir: isGroup ? (dir ?? null) : null,
      position: position ?? null,
      given: cssClasses.split(' ').filter((name) => name !== '' && !name.startsWith('statediagram-')),
      styles: css(cssStyles),
    })),
    styleClasses: definitions(db.getClasses()),
    edges: edges.map(({ start, end, label, arrowhead }) => ({ start: stable(start), end: stable(end), label: label ?? '', arrowhead })),
  };
}

// Declarations as written, joined again where mermaid split them at commas.
function css(styles) {
  return (styles ?? []).join(',');
}

// The classes `classDef` defines, each with its declarations.
function definitions(classes) {
  return [...classes.values()].map(({ id, styles }) => ({ id, styles: css(styles) }));
}

// `classes` without `clickable`, which a `click` adds.
function unclicked(classes) {
  return classes.filter((name) => name !== 'clickable');
}

// The classes a node is given, without `default`, which each has, and `clickable`.
function given(cssClasses) {
  return unclicked(cssClasses.split(' ')).filter((name) => name !== 'default');
}

function classMeaning(db) {
  const member = ({ visibility, id, classifier, parameters, returnType }) => ({
    visibility,
    id,
    classifier,
    parameters: parameters ?? null,
    returnType: returnType ?? null,
  });
  return {
    direction: db.getDirection(),
    classes: [...db.getClasses().values()].map(({ id, type, label, annotations, members, methods, parent, cssClasses, styles }) => ({
      id,
      type,
      label,
      annotations,
      members: members.map(member),
      methods: methods.map(member),
      parent: parent ?? null,
      given: given(cssClasses),
      styles: css(styles),
    })),
    styleClasses: definitions(db.styleClasses),
    namespaces: [...db.getNamespaces().values()].map(({ id, label, parent, classes, notes }) => ({
      id,
      label,
      parent: parent ?? null,
      classes: [...classes.keys()],
      notes: [...notes.keys()],
    })),
    relations: db.getRelations().map(({ id1, id2, relation, relationTitle1, relationTitle2, title }) => ({
      id1,
      id2,
      type1: relation.type1,
      type2: relation.type2,
      lineType: relation.lineType,
      title1: relationTitle1,
      title2: relationTitle2,
      title: title ?? null,
    })),
    notes: [...db.getNotes().values()].map(({ id, class: target, text, parent }) => ({ id, class: target ?? null, text, parent: parent ?? null })),
  };
}

function erMeaning(db) {
  return {
    direction: db.getDirection(),
    entities: [...db.getEntities().entries()].map(([name, { id, label, alias, attributes, cssClasses, cssStyles }]) => ({
      name,
      id,
      label,
      alias,
      attributes: attributes.map(({ type, name, keys, comment }) => ({ type, name, keys, comment })),
      given: given(cssClasses),
      styles: css(cssStyles),
    })),
    relationships: db.getRelationships().map(({ entityA, roleA, entityB, relSpec }) => ({
      entityA,
      roleA,
      entityB,
      cardA: relSpec.cardA,
      cardB: relSpec.cardB,
      relType: relSpec.relType,
    })),
    subgraphs: db.getSubGraphs().map(({ id, title, nodes, dir, classes, cssStyles }) => ({
      id,
      title,
      nodes,
      dir: dir ?? null,
      given: classes,
      styles: css(cssStyles),
    })),
    styleClasses: definitions(db.getClasses()),
  };
}

// The blocks mermaid's block renderer lays out, nested as written, and its edges. A composite without a name and a
// `space` block get a random id; a `space:<n>` is n blocks, `<id>-0` to `<id>-<n-1>`.
function blockMeaning(db) {
  const stable = stableIds();
  const block = ({ id, label, type, widthInColumns, columns, directions, children, classes, styles }) => ({
    id: stable(id),
    label: stable(label),
    type,
    width: widthInColumns ?? null,
    columns: columns ?? null,
    directions: directions ?? [],
    children: (children ?? []).map(block),
    given: classes ?? [],
    styles: css(styles),
  });
  return {
    columns: db.getBlock('root').columns,
    blocks: db.getBlocks().map(block),
    styleClasses: definitions(db.getClasses()),
    edges: db.getEdges().map(({ start, end, label, arrowTypeStart, arrowTypeEnd, thickness, pattern }) => ({
      start: stable(start),
      end: stable(end),
      label: label ?? null,
      arrowTypeStart,
      arrowTypeEnd,
      thickness,
      pattern,
    })),
  };
}

// The groups, services, junctions, edges and alignments of mermaid's architecture db, in the order it holds them.
function architectureMeaning(db) {
  const end = (edge, side) => ({
    id: edge[`${side}Id`],
    dir: edge[`${side}Dir`],
    into: edge[`${side}Into`] ?? false,
    group: edge[`${side}Group`] ?? false,
  });
  return {
    groups: db.getGroups().map(({ id, icon, title, in: parent }) => ({ id, icon: icon ?? null, title: title ?? null, parent: parent ?? null })),
    services: db.getServices().map(({ id, icon, iconText, title, in: group }) => ({
      id,
      icon: icon ?? null,
      iconText: iconText ?? null,
      title: title ?? null,
      group: group ?? null,
    })),
    junctions: db.getJunctions().map(({ id, in: group }) => ({ id, group: group ?? null })),
    edges: db.getEdges().map((edge) => ({ lhs: end(edge, 'lhs'), rhs: end(edge, 'rhs'), title: edge.title ?? null })),
    alignments: db.getLayoutHints().map(({ direction, members }) => ({ direction, members })),
  };
}

// The periods of mermaid's timeline db, each with its section and events, and the sections, title and direction.
// The db hands back arrays the next diagram empties and fills again, so they are copied; `getTasks` adds the periods to
// what it returns each time it is called, so it is called once.
function timelineMeaning(db) {
  return {
    direction: db.getDirection(),
    title: db.getCommonDb().getDiagramTitle(),
    sections: [...db.getSections()],
    periods: db.getTasks().map(({ section, task, events }) => ({ section, text: task, events: [...events] })),
  };
}

// The commits of mermaid's gitGraph db in order, each with its branch and parents, and the branches in the order drawn.
// A commit without an id gets `<seq>-<7 random hex digits>`.
function gitMeaning(db) {
  const stable = stableIds(/\b\d+-[0-9a-f]{7}\b/g);
  const types = Object.fromEntries(Object.entries(db.commitType).map(([name, value]) => [value, name]));
  return {
    direction: db.getDirection(),
    title: db.getDiagramTitle(),
    branches: db.getBranchesAsObjArray().map(({ name }) => name),
    commits: db.getCommitsArray().map(({ id, message, branch, parents, type, customType, tags }) => ({
      id: stable(id),
      message,
      branch,
      parents: parents.map(stable),
      type: types[type],
      customType: types[customType] ?? null,
      tags: [...tags],
    })),
  };
}

// The tasks of mermaid's gantt db as its renderer gets them from `getTasks`, which works their dates out and may throw,
// each date in milliseconds since 1970 UTC, and the settings the drawing reads.
function ganttMeaning(db) {
  const time = (date) => (date ? date.getTime() : null);
  return {
    title: db.getDiagramTitle(),
    axisFormat: db.getAxisFormat(),
    tickInterval: db.getTickInterval() ?? null,
    weekday: db.getWeekday(),
    sections: [...db.getSections()],
    tasks: db.getTasks().map(({ id, task, section, startTime, endTime, renderEndTime, ...tags }) => ({
      id,
      name: task,
      section,
      start: time(startTime),
      end: time(endTime),
      renderEnd: time(renderEndTime),
      tags: ['active', 'done', 'crit', 'milestone', 'vert'].filter((tag) => tags[tag]),
    })),
  };
}

// The requirements, elements and relations of mermaid's requirement db, in the order written; a field left out is ''.
// The title is left out: only mermaid's `render` hands the db the front matter's.
function requirementMeaning(db) {
  return {
    direction: db.getDirection(),
    requirements: [...db.getRequirements().values()].map(({ name, type, requirementId, text, risk, verifyMethod }) => ({
      name,
      type,
      id: requirementId,
      text,
      risk,
      verifyMethod,
    })),
    elements: [...db.getElements().values()].map(({ name, type, docRef }) => ({ name, type, docRef })),
    relations: db.getRelationships().map(({ type, src, dst }) => ({ type, src, dst })),
  };
}

// The topics of mermaid's mindmap db, each after its parent and in order among its siblings, which is the order written;
// a parent is an index in that list.
function mindmapMeaning(db) {
  const topics = [];
  const add = (node, parent) => {
    const index = topics.length;
    topics.push({
      id: node.nodeId,
      text: node.descr,
      shape: db.type2Str(node.type),
      parent,
      icon: node.icon ?? null,
      class: node.class ?? null,
    });
    for (const child of node.children) add(child, index);
  };
  const root = db.getMindmap();
  if (root) add(root, null);
  return { topics };
}

// A score is written as text: it may be NaN or infinite, which JSON does not hold.
function journeyMeaning(db) {
  return {
    title: db.getDiagramTitle(),
    sections: db.getSections().slice(),
    tasks: db.getTasks().map(({ section, task, score, people }) => ({ section, name: task, score: String(score), actors: people })),
  };
}

// A value is written as text: it may be infinite, which JSON does not hold.
function pieMeaning(db) {
  return {
    title: db.getDiagramTitle(),
    showData: db.getShowData(),
    slices: [...db.getSections()].map(([label, value]) => ({ label, value: String(value) })),
  };
}

function summary(error) {
  return String(error?.message ?? error).replace(/\s+/g, ' ').trim().slice(0, LONGEST_ERROR);
}

function corpusFiles() {
  return readdirSync(corpus, { recursive: true })
    .filter((path) => path.endsWith('.mmd'))
    .sort();
}

function writeJson(name, value) {
  writeFileSync(join(results, name), `${JSON.stringify(value, null, 1)}\n`);
}
