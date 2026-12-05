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

/// Lookups in progress; a name met again while it resolves is a cycle.
type InProgress = BTreeSet<(ModulePath, String)>;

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
    ) -> Option<String> {
        (1..=written.segments.len()).find_map(|length| {
            let prefix = written.prefix(length);
            let canonical = self.canonical_written(from, &prefix, &mut InProgress::new())?;
            if !self.is_adapter_owned(&canonical) {
                return None;
            }
            let reported = if canonical == self.adapter_module.segments() {
                written.segments.last()
            } else {
                prefix.segments.last()
            };
            reported.cloned()
        })
    }

    /// The adapter-owned names that `use glob::*`, written in `from`, binds.
    pub(super) fn glob_adapter_names(&self, from: &ModulePath, glob: &WrittenPath) -> GlobNames {
        let mut in_progress = InProgress::new();
        self.canonical_written(from, glob, &mut in_progress)
            .map_or_else(
                || GlobNames::Known(BTreeSet::new()),
                |target| self.module_adapter_names(&target, &mut BTreeSet::new()),
            )
    }

    fn module_adapter_names(
        &self,
        target: &[String],
        visited: &mut BTreeSet<ModulePath>,
    ) -> GlobNames {
        if self.is_adapter_owned(target) {
            return GlobNames::Unbounded;
        }
        let module = ModulePath::from_segments(target.to_vec());
        let mut names = BTreeSet::new();
        let Some(entry) = self.modules.get(&module) else {
            return GlobNames::Known(names);
        };
        if !visited.insert(module.clone()) {
            return GlobNames::Known(names);
        }
        for import in &entry.imports {
            let canonical = self.canonical_written(&module, &import.path, &mut InProgress::new());
            match (&import.binding, canonical) {
                (ImportBinding::Named(name), Some(target)) if self.is_adapter_owned(&target) => {
                    names.insert(name.clone());
                }
                (ImportBinding::Glob, Some(target)) => {
                    match self.module_adapter_names(&target, visited) {
                        GlobNames::Known(inner) => names.extend(inner),
                        GlobNames::Unbounded => return GlobNames::Unbounded,
                    }
                }
                _ => {}
            }
        }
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
        let key = (module.clone(), name.to_owned());
        if !in_progress.insert(key.clone()) {
            return None;
        }
        let found = self.binding(module, name, reach, in_progress);
        in_progress.remove(&key);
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
            if found.is_some() {
                return found;
            }
        }
        None
    }
}
