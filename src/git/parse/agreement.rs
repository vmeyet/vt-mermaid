//! Agreement with mermaid itself on every corpus git graph, from the oracle's committed results: level A (accepts and
//! refuses the same sources) and level B (the same direction, title, branches in order, and commits with their id,
//! written message, branch, parents, type and tags).

use serde_json::Value;

use super::db::{CommitType, Direction, GitGraph};
use super::{Limits, parse};
use crate::agreement::{assert_agrees, sanitized};

/// Mermaid has no limit of its own on a git graph.
const MERMAID: Limits = Limits { bytes: usize::MAX, commits: usize::MAX, branches: usize::MAX };

#[test]
fn the_parser_agrees_with_mermaid_on_the_corpus() {
    assert_agrees("git", |source| parse(source, MERMAID), meaning_of, comparable);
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
