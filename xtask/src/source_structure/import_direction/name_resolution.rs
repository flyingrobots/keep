//! This module owns resolving a written path to the module that defines it.
//!
//! Resolution follows `use` bindings, renames, globs and re-exports through
//! every module outside the adapter module, so an adapter-owned item is
//! recognised however many names it has been given. Visibility is ignored:
//! a private binding counts, because the law asks what a module names, not
//! what it is allowed to see. A name no declaration explains is an item, a
//! local or an external crate, and is never adapter-owned.

use std::collections::{BTreeSet, VecDeque};

use super::crate_modules::CrateModules;
use super::module_path::ModulePath;
use super::use_tree::ImportBinding;
use super::written_path::{PathAnchor, WrittenPath};

/// Whether a glob over an adapter module answers for a name it cannot list.
#[derive(Clone, Copy, Eq, PartialEq)]
enum GlobReach {
    /// A scope lookup: an unlisted name is a local, an item or a crate.
    Listed,
    /// A path walked into the module: nothing else can supply the name, so
    /// an adapter glob is taken to supply it.
    AdapterAnswers,
}

/// The lookups that may nest while one path resolves, and the glob imports
/// that may chain while a glob's names are collected. A re-export chain
/// longer than this is refused. This bounds how deep resolution nests, not
/// how much it explores; [`RESOLUTION_LOOKUP_BUDGET`] bounds that.
pub(super) const RESOLUTION_DEPTH_LIMIT: usize = 16;

/// The lookups one written path or one glob may spend. Nothing is memoised,
/// so mutual re-exports multiply the orderings explored; past this count the
/// path is refused. The committed tree's costliest resolution spends 14.
pub(super) const RESOLUTION_LOOKUP_BUDGET: usize = 1_000;

/// Why one resolution was cut off before it could settle.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) enum ResolutionRefusal {
    /// It nested past [`RESOLUTION_DEPTH_LIMIT`].
    TooDeep,
    /// It spent more than [`RESOLUTION_LOOKUP_BUDGET`] lookups.
    OverBudget,
}

/// The state of one resolution: the lookups in progress, where a name met
/// again is a cycle; the lookups spent; and why it was cut off, if it was.
/// Once cut off, every further lookup answers nothing, so exploring stops.
#[derive(Default)]
struct InProgress {
    names: BTreeSet<(ModulePath, String)>,
    lookups: usize,
    cut_off: Option<ResolutionRefusal>,
}

impl InProgress {
    fn new() -> Self {
        Self::default()
    }

    /// The answer, unless a lookup that could have changed it was cut off.
    fn settled<T>(&self, answer: T) -> Result<T, ResolutionRefusal> {
        self.cut_off.map_or(Ok(answer), Err)
    }

    /// Charges one lookup and says whether it may proceed.
    fn admits_lookup(&mut self) -> bool {
        self.lookups = self.lookups.saturating_add(1);
        if self.lookups > RESOLUTION_LOOKUP_BUDGET {
            self.cut_off.get_or_insert(ResolutionRefusal::OverBudget);
        } else if self.names.len() >= RESOLUTION_DEPTH_LIMIT {
            self.cut_off.get_or_insert(ResolutionRefusal::TooDeep);
        }
        self.cut_off.is_none()
    }
}

/// The modules one glob collection has read, and how many more glob imports
/// may chain below the one being read.
struct GlobChain {
    visited: BTreeSet<ModulePath>,
    remaining: usize,
}

/// The adapter-owned names a glob import brings into scope.
#[derive(Debug, Eq, PartialEq)]
pub(super) enum GlobNames {
    /// Exactly these names resolve into the adapter module.
    Known(BTreeSet<String>),
    /// The glob reaches an adapter module, whose names are never enumerated.
    Unbounded,
}

impl CrateModules {
    /// The first segment of `written` at which the path, named from `from`,
    /// is adapter-owned; a direct adapter path reports its final segment.
    pub(super) fn adapter_owned_name(
        &self,
        from: &ModulePath,
        written: &WrittenPath,
    ) -> Result<Option<String>, ResolutionRefusal> {
        let mut in_progress = InProgress::new();
        let name = (1..=written.segments.len()).find_map(|length| {
            // A cut-off resolution answers nothing more, so later prefixes
            // are not copied or walked once a refusal is recorded.
            if in_progress.cut_off.is_some() {
                return None;
            }
            let prefix = written.prefix(length);
            let canonical = self.canonical_written(from, &prefix, &mut in_progress)?;
            if !self.is_adapter_owned(&canonical) {
                return None;
            }
            let reported = if canonical == self.adapter_module.segments() {
                written.segments.last()
            } else {
                prefix.segments.last()
            };
            reported.cloned()
        });
        in_progress.settled(name)
    }

    /// The adapter-owned names that `use glob::*`, written in `from`, binds.
    pub(super) fn glob_adapter_names(
        &self,
        from: &ModulePath,
        glob: &WrittenPath,
    ) -> Result<GlobNames, ResolutionRefusal> {
        let mut in_progress = InProgress::new();
        let mut chain = GlobChain {
            visited: BTreeSet::new(),
            remaining: RESOLUTION_DEPTH_LIMIT,
        };
        let target = self.canonical_written(from, glob, &mut in_progress);
        let names = target.map_or_else(
            || GlobNames::Known(BTreeSet::new()),
            |target| self.module_adapter_names(&target, &mut chain, &mut in_progress),
        );
        in_progress.settled(names)
    }

    fn module_adapter_names(
        &self,
        target: &[String],
        chain: &mut GlobChain,
        in_progress: &mut InProgress,
    ) -> GlobNames {
        if self.is_adapter_owned(target) {
            return GlobNames::Unbounded;
        }
        let module = ModulePath::from_segments(target.to_vec());
        let mut names = BTreeSet::new();
        let Some(entry) = self.modules.get(&module) else {
            return GlobNames::Known(names);
        };
        if !chain.visited.insert(module.clone()) {
            return GlobNames::Known(names);
        }
        let Some(remaining) = chain.remaining.checked_sub(1) else {
            in_progress
                .cut_off
                .get_or_insert(ResolutionRefusal::TooDeep);
            return GlobNames::Known(names);
        };
        chain.remaining = remaining;
        for import in &entry.imports {
            let canonical = self.canonical_written(&module, &import.path, in_progress);
            match (&import.binding, canonical) {
                (ImportBinding::Named(name), Some(_)) => {
                    names.insert(name.clone());
                }
                (ImportBinding::Glob, Some(target)) => {
                    match self.module_adapter_names(&target, chain, in_progress) {
                        GlobNames::Known(inner) => names.extend(inner),
                        GlobNames::Unbounded => return GlobNames::Unbounded,
                    }
                }
                _ => {}
            }
        }
        chain.remaining = chain.remaining.saturating_add(1);
        // Each candidate is asked of this module as a reader would ask it,
        // so a named binding here shadows a glob that supplies the same name.
        names.retain(|name| {
            self.lookup(&module, name, GlobReach::Listed, in_progress)
                .is_some_and(|bound| self.is_adapter_owned(&bound))
        });
        GlobNames::Known(names)
    }

    fn is_adapter_owned(&self, canonical: &[String]) -> bool {
        canonical.starts_with(self.adapter_module.segments())
    }

    fn canonical_written(
        &self,
        from: &ModulePath,
        written: &WrittenPath,
        in_progress: &mut InProgress,
    ) -> Option<Vec<String>> {
        let absolute = self.absolute(from, written, in_progress)?;
        Some(self.canonical(absolute, in_progress))
    }

    /// Rewrites a written path as segments below the crate root, or `None`
    /// when its first segment is not a name this crate declares.
    fn absolute(
        &self,
        from: &ModulePath,
        written: &WrittenPath,
        in_progress: &mut InProgress,
    ) -> Option<Vec<String>> {
        let (first, rest) = written.segments.split_first()?;
        if written.anchor == PathAnchor::ExternPrelude {
            return self.crate_aliases.contains(first).then(|| rest.to_vec());
        }
        // `self::super::x` climbs exactly as `super::x` does.
        let after_self = usize::from(first == "self");
        let supers = written
            .segments
            .iter()
            .skip(after_self)
            .take_while(|segment| *segment == "super")
            .count();
        let (mut base, skipped) = match first.as_str() {
            "crate" => (Vec::new(), 1),
            "self" | "super" => (
                from.ancestor(supers)?.segments().to_vec(),
                after_self.saturating_add(supers),
            ),
            name => match self.lookup(from, name, GlobReach::Listed, in_progress) {
                Some(found) => (found, 1),
                None if self.crate_aliases.contains(name) => (Vec::new(), 1),
                None => return None,
            },
        };
        base.extend(written.segments.iter().skip(skipped).cloned());
        Some(base)
    }

    /// Follows module nesting and re-exports until a segment names an item,
    /// or the path enters the adapter module.
    fn canonical(&self, absolute: Vec<String>, in_progress: &mut InProgress) -> Vec<String> {
        let mut current = ModulePath::root();
        let mut remaining = VecDeque::from(absolute);
        while let Some(segment) = remaining.pop_front() {
            let child = current.child(&segment);
            let target = if child == self.adapter_module || self.modules.contains_key(&child) {
                child.segments().to_vec()
            } else if let Some(target) =
                self.lookup(&current, &segment, GlobReach::AdapterAnswers, in_progress)
            {
                target
            } else {
                child.segments().to_vec()
            };
            let module = ModulePath::from_segments(target);
            if self.is_adapter_owned(module.segments()) || !self.modules.contains_key(&module) {
                let mut settled = module.segments().to_vec();
                settled.extend(remaining);
                return settled;
            }
            current = module;
        }
        current.segments().to_vec()
    }

    /// The canonical path that `name` is bound to inside `module`.
    fn lookup(
        &self,
        module: &ModulePath,
        name: &str,
        reach: GlobReach,
        in_progress: &mut InProgress,
    ) -> Option<Vec<String>> {
        let entry = self.modules.get(module)?;
        if entry.children.contains(name) {
            return Some(module.child(name).segments().to_vec());
        }
        if !in_progress.admits_lookup() {
            return None;
        }
        let key = (module.clone(), name.to_owned());
        if !in_progress.names.insert(key.clone()) {
            return None;
        }
        let found = self.binding(module, name, reach, in_progress);
        in_progress.names.remove(&key);
        found
    }

    /// A named import decides the name alone; globs are consulted only when
    /// no named import binds it, as the compiler shadows globs.
    fn binding(
        &self,
        module: &ModulePath,
        name: &str,
        reach: GlobReach,
        in_progress: &mut InProgress,
    ) -> Option<Vec<String>> {
        let entry = self.modules.get(module)?;
        let mut named = entry
            .imports
            .iter()
            .filter(
                |import| matches!(&import.binding, ImportBinding::Named(bound) if bound == name),
            )
            .peekable();
        if named.peek().is_some() {
            // Imports gated by different `cfg`s may bind one name twice; the
            // adapter-owned target wins, because `cfg` is never evaluated.
            let targets: Vec<Vec<String>> = named
                .filter_map(|import| self.canonical_written(module, &import.path, in_progress))
                .collect();
            let adapter_owned = targets.iter().find(|target| self.is_adapter_owned(target));
            return adapter_owned.or_else(|| targets.first()).cloned();
        }
        self.glob_binding(module, name, reach, in_progress)
    }

    /// The first glob import of `module` that supplies `name`.
    fn glob_binding(
        &self,
        module: &ModulePath,
        name: &str,
        reach: GlobReach,
        in_progress: &mut InProgress,
    ) -> Option<Vec<String>> {
        let globs = self
            .modules
            .get(module)?
            .imports
            .iter()
            .filter(|import| import.binding == ImportBinding::Glob);
        let mut first = None;
        for import in globs {
            let Some(target) = self.canonical_written(module, &import.path, in_progress) else {
                continue;
            };
            let found = if self.is_adapter_owned(&target) {
                (reach == GlobReach::AdapterAnswers)
                    .then(|| [target, vec![name.to_owned()]].concat())
            } else {
                let source = ModulePath::from_segments(target);
                self.lookup(&source, name, reach, in_progress)
            };
            // Globs gated by different `cfg`s may supply one name twice; the
            // adapter-owned target wins, because `cfg` is never evaluated.
            match found {
                Some(target) if self.is_adapter_owned(&target) => return Some(target),
                Some(target) => {
                    first.get_or_insert(target);
                }
                None => {}
            }
        }
        first
    }
}
