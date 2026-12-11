//! Agreement with mermaid itself on every corpus git graph, from the oracle's committed results: level A (accepts and
//! refuses the same sources) and level B (the same direction, title, branches in order, and commits with their id,
//! written message, branch, parents, type and tags).
//! A source whose front matter sets the main branch's name or order (`mainBranchName`, `mainBranchOrder`) is left out:
//! that setting is not read yet.
//!
//! `cargo test --lib git::parse::agreement -- --nocapture` prints the scores and every disagreement.

use std::fs;
use std::path::Path;

use serde_json::Value;

use super::db::{CommitType, Direction, GitGraph};
use super::{Limits, parse};
use crate::source::{self, sanitized};

/// Mermaid has no limit of its own on a git graph.
const MERMAID: Limits = Limits { bytes: usize::MAX, commits: usize::MAX, branches: usize::MAX };

#[derive(Debug)]
struct Scores {
    cases: usize,
    main_branch_set: usize,
    level_a: usize,
    compared: usize,
    level_b: usize,
    disagreements: Vec<String>,
}

/// Every case agrees today; a change that breaks one lists it.
#[test]
fn the_parser_agrees_with_mermaid_on_the_corpus() {
    let scores = scores();

    println!("level A: {}/{} cases, {} more setting the main branch", scores.level_a, scores.cases, scores.main_branch_set);
    println!("level B: {}/{} cases both accept", scores.level_b, scores.compared);
    assert!(scores.disagreements.is_empty(), "{}", scores.disagreements.join("\n"));
}

fn scores() -> Scores {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let verdicts = json(&root.join("oracle/results/parse.json"));
    let meanings = json(&root.join("oracle/results/git.json"));
    let mut scores = Scores { cases: 0, main_branch_set: 0, level_a: 0, compared: 0, level_b: 0, disagreements: Vec::new() };
    for (path, verdict) in verdicts["cases"].as_object().unwrap().iter().filter(|(path, _)| path.starts_with("git/")) {
        let source = fs::read_to_string(root.join("corpus").join(path)).unwrap();
        if source::prepare(&source).config.contains("mainBranch") {
            scores.main_branch_set += 1;
            continue;
        }
        let parsed = parse(&source, MERMAID);
        let mermaid_accepts = verdict["accepted"].as_bool().unwrap();
        scores.cases += 1;
        if mermaid_accepts == parsed.is_ok() {
            scores.level_a += 1;
        } else {
            scores.disagreements.push(format!(
                "A {path}: mermaid {}, here {:?}",
                if mermaid_accepts { "accepts" } else { "refuses" },
                parsed.as_ref().err()
            ));
        }
        if let (Some(meaning), Ok(graph)) = (meanings["cases"].get(path), &parsed) {
            scores.compared += 1;
            let ours = meaning_of(graph);
            let theirs = comparable(meaning);
            if ours == theirs {
                scores.level_b += 1;
            } else {
                scores.disagreements.push(format!("B {path}:\n  mermaid {theirs:?}\n  here    {ours:?}"));
            }
        }
    }
    scores
}

fn json(path: &Path) -> Value {
    serde_json::from_str(&fs::read_to_string(path).unwrap()).unwrap()
}

/// The oracle's meaning, each part one line, texts made comparable; the message mermaid makes up for a merge or a
/// cherry-pick is left out.
fn comparable(meaning: &Value) -> Vec<String> {
    let text = |value: &Value| sanitized(value.as_str().unwrap_or_default());
    let texts = |values: &Value| values.as_array().unwrap().iter().map(text).collect::<Vec<_>>();
    let mut lines = vec![format!("direction {}", meaning["direction"].as_str().unwrap()), format!("title {:?}", text(&meaning["title"]))];
    lines.extend(texts(&meaning["branches"]).into_iter().map(|branch| format!("branch {branch:?}")));
    lines.extend(meaning["commits"].as_array().unwrap().iter().map(|commit| {
        let made_up = matches!(commit["type"].as_str(), Some("MERGE" | "CHERRY_PICK"));
        format!(
            "commit {:?} {:?} on {:?} after {:?} {} {} {:?}",
            text(&commit["id"]),
            if made_up { String::new() } else { text(&commit["message"]) },
            text(&commit["branch"]),
            texts(&commit["parents"]),
            commit["type"].as_str().unwrap(),
            commit["customType"].as_str().unwrap_or("-"),
            texts(&commit["tags"])
        )
    }));
    lines
}

/// The meaning the oracle writes: an id mermaid makes up is `id-<n>`, the n-th of them in order.
fn meaning_of(graph: &GitGraph) -> Vec<String> {
    let direction = match graph.direction {
        Direction::LeftRight => "LR",
        Direction::TopBottom => "TB",
        Direction::BottomTop => "BT",
    };
    let mut ids = Vec::with_capacity(graph.commits.len());
    let mut made_up = 0;
    for commit in &graph.commits {
        if let Some(id) = &commit.id {
            ids.push(sanitized(id));
        } else {
            made_up += 1;
            ids.push(format!("id-{made_up}"));
        }
    }
    let mut lines =
        vec![format!("direction {direction}"), format!("title {:?}", graph.title.as_deref().map(sanitized).unwrap_or_default())];
    lines.extend(graph.branches.iter().map(|branch| format!("branch {:?}", sanitized(branch))));
    lines.extend(graph.commits.iter().zip(&ids).map(|(commit, id)| {
        let parents: Vec<&String> = commit.parents.iter().map(|&parent| &ids[parent]).collect();
        let tags: Vec<String> = commit.tags.iter().map(|tag| sanitized(tag)).collect();
        format!(
            "commit {id:?} {:?} on {:?} after {parents:?} {} {} {tags:?}",
            sanitized(&commit.message),
            sanitized(&graph.branches[commit.branch]),
            type_name(commit.commit_type),
            commit.custom_type.map_or("-", type_name)
        )
    }));
    lines
}

fn type_name(commit_type: CommitType) -> &'static str {
    match commit_type {
        CommitType::Normal => "NORMAL",
        CommitType::Reverse => "REVERSE",
        CommitType::Highlight => "HIGHLIGHT",
        CommitType::Merge => "MERGE",
        CommitType::CherryPick => "CHERRY_PICK",
    }
}
