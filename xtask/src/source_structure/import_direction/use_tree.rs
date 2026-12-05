//! This module owns the expansion of one `use` item into the names it binds.

use std::iter::Peekable;
use std::slice::Iter;

use super::rust_token::RustToken;
use super::written_path::{PathAnchor, WrittenPath};

/// Nested groups deeper than this are refused instead of recursed into.
const GROUP_DEPTH_LIMIT: u8 = 16;

/// What one leaf of a `use` tree introduces into its module.
#[derive(Clone, Debug, Eq, PartialEq)]
pub(super) enum ImportBinding {
    /// The leaf binds this name: the last segment, or its `as` rename.
    Named(String),
    /// The leaf is `*` and binds every nameable item of the path.
    Glob,
    /// The leaf is renamed to `_` and binds no name.
    Unnamed,
}

/// One leaf of a `use` tree: the full path it names and what it binds.
#[derive(Clone, Debug, Eq, PartialEq)]
pub(super) struct Import {
    pub(super) path: WrittenPath,
    pub(super) binding: ImportBinding,
}

/// A `use` item whose tokens do not form a use tree.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) enum UseTreeError {
    Malformed,
    TooDeep,
}

type Tokens<'tokens> = Peekable<Iter<'tokens, RustToken>>;

/// Expands the tokens between `use` and its `;` into one import per leaf.
pub(super) fn imports(tokens: &[RustToken]) -> Result<Vec<Import>, UseTreeError> {
    let mut tokens = tokens.iter().peekable();
    let root = WrittenPath {
        anchor: PathAnchor::Scope,
        segments: Vec::new(),
    };
    let mut leaves = Vec::new();
    tree(&mut tokens, &root, GROUP_DEPTH_LIMIT, &mut leaves)?;
    if tokens.next().is_some() {
        return Err(UseTreeError::Malformed);
    }
    Ok(leaves)
}

/// Parses one tree below `prefix`. A leading `::` anchors this tree, and
/// every leaf under it, in the extern prelude; it may only open a path, so
/// each leaf of `{::a, b}` keeps its own anchor.
fn tree(
    tokens: &mut Tokens<'_>,
    prefix: &WrittenPath,
    depth: u8,
    leaves: &mut Vec<Import>,
) -> Result<(), UseTreeError> {
    let mut path = prefix.clone();
    if eat_path_separator(tokens) {
        if !prefix.segments.is_empty() {
            return Err(UseTreeError::Malformed);
        }
        path.anchor = PathAnchor::ExternPrelude;
    }
    loop {
        match tokens.next() {
            Some(token) if token.name().is_some() => {
                path.segments.extend(token.name().map(str::to_owned));
            }
            Some(RustToken::Punctuation('*')) => {
                leaves.push(Import {
                    path,
                    binding: ImportBinding::Glob,
                });
                return Ok(());
            }
            Some(RustToken::Punctuation('{')) => return group(tokens, &path, depth, leaves),
            _ => return Err(UseTreeError::Malformed),
        }
        if !eat_path_separator(tokens) {
            break;
        }
    }
    let (segments, binding) = named_leaf(tokens, path.segments)?;
    leaves.push(Import {
        path: WrittenPath {
            anchor: path.anchor,
            segments,
        },
        binding,
    });
    Ok(())
}

fn group(
    tokens: &mut Tokens<'_>,
    prefix: &WrittenPath,
    depth: u8,
    leaves: &mut Vec<Import>,
) -> Result<(), UseTreeError> {
    let depth = depth.checked_sub(1).ok_or(UseTreeError::TooDeep)?;
    loop {
        if tokens.next_if_eq(&&RustToken::Punctuation('}')).is_some() {
            return Ok(());
        }
        tree(tokens, prefix, depth, leaves)?;
        match tokens.next() {
            Some(RustToken::Punctuation(',')) => {}
            Some(RustToken::Punctuation('}')) => return Ok(()),
            _ => return Err(UseTreeError::Malformed),
        }
    }
}

type Leaf = (Vec<String>, ImportBinding);

/// `a::b::{self}` names `a::b`, so a trailing `self` is dropped before binding.
fn named_leaf(tokens: &mut Tokens<'_>, mut segments: Vec<String>) -> Result<Leaf, UseTreeError> {
    if segments.len() > 1 && segments.last().is_some_and(|last| last == "self") {
        segments.pop();
    }
    let renamed = tokens
        .next_if(|token| token.keyword() == Some("as"))
        .is_some();
    let name = if renamed {
        match tokens.next() {
            Some(token) => token
                .name()
                .map(str::to_owned)
                .ok_or(UseTreeError::Malformed)?,
            None => return Err(UseTreeError::Malformed),
        }
    } else {
        segments.last().cloned().ok_or(UseTreeError::Malformed)?
    };
    let binding = if name == "_" {
        ImportBinding::Unnamed
    } else {
        ImportBinding::Named(name)
    };
    Ok((segments, binding))
}

/// Consumes `::` when it is next; a lone colon is left in place.
fn eat_path_separator(tokens: &mut Tokens<'_>) -> bool {
    let mut ahead = tokens.clone();
    let colon = RustToken::Punctuation(':');
    if ahead.next() == Some(&colon) && ahead.next() == Some(&colon) {
        *tokens = ahead;
        return true;
    }
    false
}

#[cfg(test)]
#[path = "use_tree_tests.rs"]
mod tests;
