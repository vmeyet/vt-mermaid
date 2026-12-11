//! What the gitGraph grammar hands mermaid's db (`gitGraphAst.ts`), one statement at a time.

use super::lexer::{CommitType, Direction};

/// What a commit, merge or cherry-pick statement writes after its keyword and branch name.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(super) struct Options {
    pub(super) id: Option<String>,
    pub(super) message: Option<String>,
    pub(super) tags: Vec<String>,
    pub(super) commit_type: Option<CommitType>,
    pub(super) parent: Option<String>,
}

/// What a statement of the grammar hands the db.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum Statement {
    Direction(Direction),
    Title(String),
    Commit(Options),
    Branch { name: String, order: u64 },
    Merge { branch: String, options: Options },
    Checkout(String),
    CherryPick(Options),
}
