//! What holds what: subgraphs, composite states and the nodes in them. A source can name a group inside itself, so
//! every step is checked before it closes a cycle.

use std::collections::HashMap;
use std::iter;

/// Whether `child` is `parent` or holds it, so putting `child` in `parent` would close a cycle, as mermaid's
/// `wouldCreateContainmentCycle` finds it. What `parent_of` gives must hold no cycle yet.
pub(crate) fn closes_cycle<Id: Copy + PartialEq>(child: Id, parent: Id, parent_of: impl Fn(Id) -> Option<Id>) -> bool {
    iter::successors(Some(parent), |&id| parent_of(id)).any(|id| id == child)
}

/// A subgraph's id and the ids it lists.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Listing<'a> {
    pub(crate) id: &'a str,
    pub(crate) members: &'a [String],
}

/// The place in `subgraphs`, given in the order they close, of the one holding each id they list, as mermaid's
/// `getData` finds it: the first listing the id, passing over one the id already holds. The last closed is read
/// first, so of two listing each other it holds the other.
pub(crate) fn holders<'a>(subgraphs: &[Listing<'a>]) -> HashMap<&'a str, usize> {
    let mut holders: HashMap<&str, usize> = HashMap::new();
    for (index, subgraph) in subgraphs.iter().enumerate().rev() {
        for member in subgraph.members {
            if !closes_cycle(member.as_str(), subgraph.id, |id| holders.get(id).map(|&holder| subgraphs[holder].id)) {
                holders.insert(member, index);
            }
        }
    }
    holders
}

#[cfg(test)]
mod tests {
    use super::*;

    fn held(subgraphs: &[(&str, &[&str])]) -> Vec<(String, String)> {
        let members: Vec<Vec<String>> =
            subgraphs.iter().map(|(_, members)| members.iter().map(|member| (*member).to_owned()).collect()).collect();
        let listings: Vec<Listing<'_>> = subgraphs.iter().zip(&members).map(|(&(id, _), members)| Listing { id, members }).collect();
        let mut held: Vec<(String, String)> =
            holders(&listings).into_iter().map(|(member, holder)| (member.to_owned(), listings[holder].id.to_owned())).collect();
        held.sort();
        held
    }

    fn pairs(pairs: &[(&str, &str)]) -> Vec<(String, String)> {
        pairs.iter().map(|&(member, holder)| (member.to_owned(), holder.to_owned())).collect()
    }

    #[test]
    fn the_first_subgraph_listing_an_id_holds_it() {
        assert_eq!(held(&[("A", &["x"]), ("B", &["x", "A"])]), pairs(&[("A", "B"), ("x", "A")]));
    }

    #[test]
    fn of_two_subgraphs_listing_each_other_the_last_closed_holds_the_other() {
        assert_eq!(held(&[("A", &["B"]), ("B", &["A"])]), pairs(&[("A", "B")]));
    }

    #[test]
    fn a_subgraph_never_goes_into_one_it_holds_however_deep() {
        assert_eq!(held(&[("C", &["A"]), ("B", &["C"]), ("A", &["B"])]), pairs(&[("B", "A"), ("C", "B")]));
    }
}
