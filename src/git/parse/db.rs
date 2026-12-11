//! Mermaid's gitGraph db (`gitGraphAst.ts`): what each statement adds to the graph, or refuses, in its order.

use std::collections::HashMap;

pub(in crate::git) use super::lexer::{CommitType, Direction};
use super::{Invalid, Limits};
use crate::error::Error;
use crate::source::yaml::{self, Value};

/// A git graph as mermaid's db holds it once the source is read.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(in crate::git) struct GitGraph {
    pub(in crate::git) direction: Direction,
    /// The last `title`'s text, none when it is empty.
    pub(in crate::git) title: Option<String>,
    /// Branch names in the order drawn: by `order:`, then as made, `main` first.
    pub(in crate::git) branches: Vec<String>,
    /// In the order made, without those a later commit took the id of.
    pub(in crate::git) commits: Vec<Commit>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(in crate::git) struct Commit {
    /// As written; none where mermaid makes one up from random digits, which is drawn nowhere.
    pub(in crate::git) id: Option<String>,
    /// As written; empty for merges and cherry-picks, whose message mermaid makes up and draws nowhere.
    pub(in crate::git) message: String,
    /// Its branch's place in [`GitGraph::branches`].
    pub(in crate::git) branch: usize,
    /// Places in [`GitGraph::commits`]: the commit it follows, then the one it merges or cherry-picks.
    pub(in crate::git) parents: Vec<usize>,
    pub(in crate::git) commit_type: CommitType,
    /// The type a merge names, which it is drawn as.
    pub(in crate::git) custom_type: Option<CommitType>,
    pub(in crate::git) tags: Vec<String>,
}

/// The branch a git graph starts on, as the settings `mainBranchName` and `mainBranchOrder` give it: `main` at 0 unless
/// set.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct MainBranch {
    name: String,
    order: u64,
}

impl MainBranch {
    /// The main branch the front matter's YAML or the directives' JSON in `config` set.
    pub(super) fn read(config: &str) -> Self {
        let name = yaml::setting(config, "mainBranchName").and_then(|name| name.text()).unwrap_or_else(|| "main".to_owned());
        Self { name, order: yaml::setting(config, "mainBranchOrder").map_or(0, |order| whole_order(&order)) }
    }
}

/// `order` rounded up, 0 when negative or not a number: made first, the main branch sorts among the branches' whole
/// orders as `order` does.
fn whole_order(order: &Value) -> u64 {
    let Value::Number(number) = order else { return 0 };
    #[expect(clippy::cast_possible_truncation, clippy::cast_sign_loss, reason = "saturates, as a branch's order does")]
    number.parse::<f64>().map_or(0, |number| number.ceil() as u64)
}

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

/// The git graph `statements` make from `main`, refused once they make more commits or branches than `limits` allow.
pub(super) fn apply(statements: Vec<Statement>, main: MainBranch, limits: Limits) -> Result<GitGraph, Error> {
    let mut db = Db::new(main, limits);
    for statement in statements {
        match statement {
            Statement::Direction(direction) => db.direction = direction,
            Statement::Title(title) => db.title = Some(title).filter(|title| !title.is_empty()),
            Statement::Commit(options) => db.commit(options)?,
            Statement::Branch { name, order } => db.branch(name, order)?,
            Statement::Merge { branch, options } => db.merge(&branch, options)?,
            Statement::Checkout(branch) => db.checkout(branch)?,
            Statement::CherryPick(options) => db.cherry_pick(options)?,
        }
    }
    Ok(db.finish())
}

/// A branch as the db holds it while statements are applied.
#[derive(Debug)]
struct Branch {
    name: String,
    order: u64,
    /// Its last commit's place in `Db::made`.
    head: Option<usize>,
}

/// Mermaid's db as statements are applied: commits refer to each other by their place in `made`, which a later commit
/// taking their id stands for, as mermaid looks commits up by id.
#[derive(Debug)]
struct Db {
    limits: Limits,
    direction: Direction,
    title: Option<String>,
    branches: Vec<Branch>,
    current: usize,
    /// Every commit made, those whose id a later one took included; their parents not yet looked up.
    made: Vec<Commit>,
    /// The place in `made` of the last commit with each written id.
    by_id: HashMap<String, usize>,
}

impl Db {
    fn new(main: MainBranch, limits: Limits) -> Self {
        let main = Branch { name: main.name, order: main.order, head: None };
        Self {
            limits,
            direction: Direction::LeftRight,
            title: None,
            branches: vec![main],
            current: 0,
            made: Vec::new(),
            by_id: HashMap::new(),
        }
    }

    fn commit(&mut self, options: Options) -> Result<(), Error> {
        self.make(Commit {
            id: options.id,
            message: options.message.unwrap_or_default(),
            branch: self.current,
            parents: self.head().into_iter().collect(),
            commit_type: options.commit_type.unwrap_or(CommitType::Normal),
            custom_type: None,
            tags: options.tags,
        })
    }

    fn branch(&mut self, name: String, order: u64) -> Result<(), Error> {
        if self.position(&name).is_some() {
            return Err(Invalid::BranchExists { branch: name }.into());
        }
        if self.branches.len() >= self.limits.branches {
            return Err(Error::TooManyBranches { branches: self.branches.len() + 1 });
        }
        self.branches.push(Branch { name, order, head: self.head() });
        self.current = self.branches.len() - 1;
        Ok(())
    }

    fn merge(&mut self, other: &str, options: Options) -> Result<(), Error> {
        let current_name = &self.branches[self.current].name;
        let other_branch = self.position(other);
        let current_commit = self.head().map(|commit| self.resolved(commit));
        let other_commit = other_branch.and_then(|branch| self.branches[branch].head).map(|commit| self.resolved(commit));
        let head_made_on_other = current_commit.is_some_and(|commit| Some(self.made[commit].branch) == other_branch);
        if (head_made_on_other && other_commit.is_some()) || current_name == other {
            return Err(Invalid::MergeItself { branch: other.to_owned() }.into());
        }
        let Some(current_commit) = current_commit else { return Err(Invalid::EmptyBranch { branch: current_name.clone() }.into()) };
        if other_branch.is_none() {
            return Err(Invalid::UnknownBranch { branch: other.to_owned() }.into());
        }
        let Some(other_commit) = other_commit else { return Err(Invalid::EmptyBranch { branch: other.to_owned() }.into()) };
        if other_commit == current_commit {
            return Err(Invalid::SameHead { branch: other.to_owned() }.into());
        }
        if let Some(id) = options.id.as_ref().filter(|id| self.by_id.contains_key(*id)) {
            return Err(Invalid::IdTaken { id: id.clone() }.into());
        }
        self.make(Commit {
            id: options.id,
            message: String::new(),
            branch: self.current,
            parents: vec![current_commit, other_commit],
            commit_type: CommitType::Merge,
            custom_type: options.commit_type,
            tags: options.tags,
        })
    }

    fn cherry_pick(&mut self, options: Options) -> Result<(), Error> {
        let Some(id) = &options.id else { return Err(Invalid::UnknownCommit { id: None }.into()) };
        let Some(&source) = self.by_id.get(id) else { return Err(Invalid::UnknownCommit { id: Some(id.clone()) }.into()) };
        let source_commit = &self.made[source];
        if let Some(parent) = options.parent.as_ref().filter(|parent| !self.has_parent(source, parent)) {
            return Err(Invalid::NotAParent { parent: parent.clone() }.into());
        }
        let is_merge = source_commit.commit_type == CommitType::Merge;
        if is_merge && options.parent.is_none() {
            return Err(Invalid::MergeWithoutParent { id: id.clone() }.into());
        }
        if source_commit.branch == self.current {
            return Err(Invalid::AlreadyOnBranch { id: id.clone() }.into());
        }
        let Some(head) = self.head() else { return Err(Invalid::EmptyBranch { branch: self.branches[self.current].name.clone() }.into()) };
        let tags = if options.tags.is_empty() {
            let merge_parent = options.parent.as_ref().filter(|_| is_merge).map(|parent| format!("|parent:{parent}")).unwrap_or_default();
            vec![format!("cherry-pick:{id}{merge_parent}")]
        } else {
            options.tags.into_iter().filter(|tag| !tag.is_empty()).collect()
        };
        self.make(Commit {
            id: None,
            message: String::new(),
            branch: self.current,
            parents: vec![head, source],
            commit_type: CommitType::CherryPick,
            custom_type: None,
            tags,
        })
    }

    fn checkout(&mut self, branch: String) -> Result<(), Error> {
        self.current = self.position(&branch).ok_or(Invalid::UnknownBranch { branch })?;
        Ok(())
    }

    /// The last commit of the branch checked out.
    fn head(&self) -> Option<usize> {
        self.branches[self.current].head
    }

    fn position(&self, name: &str) -> Option<usize> {
        self.branches.iter().position(|branch| branch.name == name)
    }

    /// Whether the commit made at `made` follows one written with `id`.
    fn has_parent(&self, made: usize, id: &str) -> bool {
        self.made[made].parents.iter().any(|&parent| self.made[parent].id.as_deref() == Some(id))
    }

    /// The commit standing for the one made at `made`: the last made with its id.
    fn resolved(&self, made: usize) -> usize {
        self.made[made].id.as_ref().map_or(made, |id| self.by_id[id])
    }

    fn make(&mut self, commit: Commit) -> Result<(), Error> {
        if self.made.len() >= self.limits.commits {
            return Err(Error::TooManyCommits { commits: self.made.len() + 1 });
        }
        if let Some(id) = &commit.id {
            self.by_id.insert(id.clone(), self.made.len());
        }
        self.branches[self.current].head = Some(self.made.len());
        self.made.push(commit);
        Ok(())
    }

    /// The graph drawn: commits whose id a later one took left out, parents looked up, branches put in order.
    fn finish(self) -> GitGraph {
        let resolved: Vec<usize> = (0..self.made.len()).map(|made| self.resolved(made)).collect();
        let is_kept = |made: usize| resolved[made] == made;
        let kept: Vec<usize> = (0..self.made.len()).filter(|&made| is_kept(made)).collect();
        let place = places(&kept, self.made.len());
        let mut order: Vec<usize> = (0..self.branches.len()).collect();
        order.sort_by_key(|&branch| self.branches[branch].order);
        let drawn_at = places(&order, self.branches.len());
        let commits = self
            .made
            .into_iter()
            .enumerate()
            .filter(|&(made, _)| is_kept(made))
            .map(|(_, commit)| {
                let parents = commit.parents.iter().map(|&parent| place[resolved[parent]]).collect();
                Commit { branch: drawn_at[commit.branch], parents, ..commit }
            })
            .collect();
        let branches = order.iter().map(|&branch| self.branches[branch].name.clone()).collect();
        GitGraph { direction: self.direction, title: self.title, branches, commits }
    }
}

/// For each of `count` items, its place in `order`, which lists some of them.
fn places(order: &[usize], count: usize) -> Vec<usize> {
    let mut places = vec![0; count];
    for (place, &item) in order.iter().enumerate() {
        places[item] = place;
    }
    places
}

#[cfg(test)]
mod tests {
    use super::super::parse;
    use super::*;

    fn read(source: &str) -> Result<GitGraph, Error> {
        parse(source, Limits::DRAWN)
    }

    fn refused(statements: &str) -> Error {
        read(&format!("gitGraph\n{statements}")).unwrap_err()
    }

    fn text(text: &str) -> String {
        text.to_owned()
    }

    #[test]
    fn each_db_error_is_raised_where_mermaid_raises_it_in_its_order() {
        let cases = [
            ("branch main", Invalid::BranchExists { branch: text("main") }),
            ("commit\nbranch a\nmerge main", Invalid::MergeItself { branch: text("main") }),
            ("merge main", Invalid::MergeItself { branch: text("main") }),
            ("branch a\ncommit\ncheckout main\nmerge a", Invalid::EmptyBranch { branch: text("main") }),
            ("commit\nmerge a", Invalid::UnknownBranch { branch: text("a") }),
            ("branch a\ncheckout main\ncommit\nmerge a", Invalid::EmptyBranch { branch: text("a") }),
            ("commit\nbranch a\ncheckout main\nmerge a", Invalid::SameHead { branch: text("a") }),
            ("commit id: \"x\"\nbranch a\ncommit\ncheckout main\nmerge a id: \"x\"", Invalid::IdTaken { id: text("x") }),
            ("cherry-pick", Invalid::UnknownCommit { id: None }),
            ("cherry-pick id: \"x\"", Invalid::UnknownCommit { id: Some(text("x")) }),
            (
                "commit\nbranch a\ncommit id: \"x\"\ncheckout main\ncherry-pick id: \"x\" parent: \"z\"",
                Invalid::NotAParent { parent: text("z") },
            ),
            (
                "commit\nbranch a\ncommit\ncheckout main\ncommit\nmerge a id: \"m\"\ncheckout a\ncherry-pick id: \"m\"",
                Invalid::MergeWithoutParent { id: text("m") },
            ),
            ("commit id: \"x\"\ncherry-pick id: \"x\"", Invalid::AlreadyOnBranch { id: text("x") }),
            ("branch a\ncommit id: \"x\"\ncheckout main\ncherry-pick id: \"x\"", Invalid::EmptyBranch { branch: text("main") }),
            ("checkout a", Invalid::UnknownBranch { branch: text("a") }),
        ];

        for (statements, invalid) in cases {
            assert_eq!(refused(statements), invalid.into(), "{statements:?}");
        }
    }

    #[test]
    fn a_cherry_pick_without_tags_is_tagged_with_its_source_and_the_parent_of_a_merge() {
        let source = "gitGraph\n  commit id: \"p\"\n  branch a\n  commit id: \"x\"\n  checkout main\n  commit\n  merge a id: \"m\"\n  checkout a\n  \
                      cherry-pick id: \"m\" parent: \"x\"\n  checkout main\n  cherry-pick id: \"x\" tag: \"\" tag: \"t\"\n";

        let tags = read(source).map(|graph| graph.commits.into_iter().map(|commit| commit.tags).collect::<Vec<_>>());

        assert_eq!(tags.map(|tags| tags[4..].to_vec()), Ok(vec![vec![text("cherry-pick:m|parent:x")], vec![text("t")]]));
    }

    #[test]
    fn a_commit_taking_a_written_id_replaces_the_earlier_one_for_every_commit_after_it() {
        let graph = read("gitGraph\n  commit id: \"a\"\n  commit\n  commit id: \"a\" msg: \"later\"\n").unwrap();

        let commits: Vec<(Option<&str>, &[usize])> =
            graph.commits.iter().map(|commit| (commit.id.as_deref(), commit.parents.as_slice())).collect();
        assert_eq!(commits, [(None, &[1][..]), (Some("a"), &[0][..])]);
    }

    #[test]
    fn branches_are_drawn_by_order_then_as_made_and_commits_point_at_their_place() {
        let graph = read("gitGraph\n  branch a order: 2\n  branch b order: 1\n  branch c\n  commit\n").unwrap();

        assert_eq!(graph.branches, [text("main"), text("c"), text("b"), text("a")]);
        assert_eq!(graph.commits[0].branch, 1);
    }

    #[test]
    fn the_main_branch_takes_the_name_and_the_order_the_settings_give_it() {
        let graph = read(
            "---\nconfig:\n  gitGraph:\n    mainBranchName: trunk\n    mainBranchOrder: 1.5\n---\ngitGraph\n  branch a order: 1\n  \
                          branch b order: 2\n  checkout trunk\n  commit\n",
        )
        .unwrap();

        assert_eq!(graph.branches, [text("a"), text("trunk"), text("b")]);
        assert_eq!(graph.commits[0].branch, 1);
    }

    #[test]
    fn a_main_branch_order_not_a_number_or_negative_is_first() {
        let orders: Vec<u64> =
            ["-3", "'2'", "1e30"].iter().map(|order| MainBranch::read(&format!("mainBranchOrder: {order}")).order).collect();

        assert_eq!(orders, [0, 0, u64::MAX]);
    }

    #[test]
    fn a_merge_follows_both_heads_and_keeps_the_type_it_names() {
        let graph = read("gitGraph\n  commit\n  branch a\n  commit\n  checkout main\n  commit\n  merge a type: REVERSE\n").unwrap();

        let merge = &graph.commits[3];
        assert_eq!(
            (merge.parents.as_slice(), merge.commit_type, merge.custom_type),
            (&[2, 1][..], CommitType::Merge, Some(CommitType::Reverse))
        );
    }

    #[test]
    fn the_last_title_counts_and_an_empty_one_leaves_none() {
        assert_eq!(
            read("gitGraph TB:\n  title a\n").map(|graph| (graph.direction, graph.title)),
            Ok((Direction::TopBottom, Some(text("a"))))
        );
        assert_eq!(read("gitGraph\n  title a\n  title\n").map(|graph| graph.title), Ok(None));
    }
}
