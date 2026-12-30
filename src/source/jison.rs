//! The machine a jison lexer runs on: a stack of start conditions, and one rule matched at a time.

use std::ops::Range;

use super::cursor::{Token, TokenKind};
use super::lexer::line_of;

/// What a rule does to the stack of states.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Step<S> {
    Stay,
    Push(S),
    Pop,
    PopTwice,
    /// Pops, then pushes.
    Swap(S),
    /// Pops twice, then pushes.
    Leave(S),
}

/// A rule that matched: how far the match goes, the token it gives if any, where the token's text is after the match's
/// start, and its step.
#[derive(Debug, Clone)]
pub(crate) struct Matched<K, S> {
    pub(crate) length: usize,
    pub(crate) kind: Option<K>,
    pub(crate) text: Range<usize>,
    pub(crate) step: Step<S>,
}

impl<K, S> Matched<K, S> {
    /// A token whose text is the whole match.
    pub(crate) const fn token(length: usize, kind: K, step: Step<S>) -> Self {
        Self { length, kind: Some(kind), text: 0..length, step }
    }

    pub(crate) const fn skip(length: usize, step: Step<S>) -> Self {
        Self { length, kind: None, text: 0..0, step }
    }
}

/// Every token of `text`, ending with a `K::FINISHED`, as `rule` matches them, handed the state and the position it is
/// tried at; text no rule matches is the error `unrecognized` makes of its line.
///
/// As jison does, the rules are tried once more at the end of the text, where only those matching nothing can match.
// Inlined with its rules in each lexer: called apart, it reads a long run of one-character tokens a third slower.
#[inline]
pub(crate) fn tokens<K: TokenKind, S: Copy, E>(
    text: &str,
    initial: S,
    rule: impl Fn(S, usize) -> Result<Option<Matched<K, S>>, E>,
    unrecognized: impl Fn(usize) -> E,
) -> Result<Vec<Token<K>>, E> {
    let mut states = Vec::new();
    let mut position = 0;
    let mut tokens = Vec::new();
    let mut done = false;
    while !done {
        done = position == text.len();
        let Some(matched) = rule(*states.last().unwrap_or(&initial), position)? else {
            if done {
                break;
            }
            return Err(unrecognized(line_of(text, position)));
        };
        let Range { start, end } = matched.text;
        tokens.extend(matched.kind.map(|kind| Token { kind, start: position + start, end: position + end }));
        position += matched.length;
        take(&mut states, matched.step);
    }
    tokens.push(Token { kind: K::FINISHED, start: text.len(), end: text.len() });
    Ok(tokens)
}

/// Takes `step` on the `states` above the initial one, which jison never pops.
#[inline]
fn take<S>(states: &mut Vec<S>, step: Step<S>) {
    let popped = match step {
        Step::Stay | Step::Push(_) => 0,
        Step::Pop | Step::Swap(_) => 1,
        Step::PopTwice | Step::Leave(_) => 2,
    };
    states.truncate(states.len().saturating_sub(popped));
    if let Step::Push(state) | Step::Swap(state) | Step::Leave(state) = step {
        states.push(state);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The states left, the last on top, by `step`, from `states` above the initial one.
    fn left(states: &[char], step: Step<char>) -> Vec<char> {
        let mut states = states.to_vec();
        take(&mut states, step);
        states
    }

    #[test]
    fn a_step_pops_then_pushes_and_never_pops_the_initial_state() {
        assert_eq!(left(&['a', 'b'], Step::Stay), ['a', 'b']);
        assert_eq!(left(&['a'], Step::Push('b')), ['a', 'b']);
        assert_eq!(left(&['a', 'b'], Step::Pop), ['a']);
        assert_eq!(left(&['a', 'b', 'c'], Step::PopTwice), ['a']);
        assert_eq!(left(&['a', 'b'], Step::Swap('c')), ['a', 'c']);
        assert_eq!(left(&['a', 'b', 'c'], Step::Leave('d')), ['a', 'd']);
        assert_eq!(left(&['a'], Step::PopTwice), [' '; 0]);
        assert_eq!(left(&[], Step::Swap('a')), ['a']);
    }
}
