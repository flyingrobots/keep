//! This module owns the crate's module tree as its source files declare it.
//!
//! The tree is built by following `mod` declarations from the crate root, the
//! way the compiler finds modules, so a module's path never depends on a
//! guess from its filename. The adapter module is recorded as a name and
//! never opened: everything below it is adapter-owned by definition.

use std::collections::btree_map::Entry;
use std::collections::{BTreeMap, BTreeSet};

use super::import_direction_error::ImportDirectionError;
use super::module_path::ModulePath;
use super::module_source::{ChildBody, ChildModule, ModuleSource, scan};
use super::rust_token::tokens;
use super::use_tree::Import;
use super::written_path::WrittenPath;

/// One module of the crate, with the file that spells it.
#[derive(Debug)]
pub(super) struct Module {
    pub(super) file: String,
    pub(super) imports: Vec<Import>,
    pub(super) references: Vec<WrittenPath>,
    pub(super) identifiers: BTreeSet<String>,
    pub(super) children: BTreeSet<String>,
    /// Whether the module splices in source the tree never reads.
    pub(super) includes_source: bool,
}

/// Every module outside the adapter module, by crate-relative path.
#[derive(Debug)]
pub(super) struct CrateModules {
    pub(super) modules: BTreeMap<ModulePath, Module>,
    /// Names that `extern crate self as name;` binds to the crate root.
    pub(super) crate_aliases: BTreeSet<String>,
    pub(super) adapter_module: ModulePath,
}

/// The module files one walk may read. A file shared by `#[path]` is read
/// once for every module path that reaches it, so sharing can multiply the
/// reads without any cycle; past this count the walk is refused. The
/// committed tree reads 132.
pub(super) const MODULE_LOAD_BUDGET: usize = 2_000;

/// How a file decides the directory of its file children.
#[derive(Clone, Copy, Eq, PartialEq)]
enum DirectoryOwnership {
    /// `lib.rs`, `mod.rs` and `#[path]` files own the directory they sit in.
    Owner,
    /// `name.rs` keeps its children in the sibling directory `name/`.
    Named,
}

struct PendingFile {
    module: ModulePath,
    file: String,
    ownership: DirectoryOwnership,
    /// The files of the modules above this one, outermost first. A file
    /// that appears here again would be loaded without end; the same file
    /// on a separate branch is a different module and is admitted.
    ancestry: Vec<String>,
}

impl PendingFile {
    /// Where the file's own module body places its children.
    fn placement(&self) -> Placement<'_> {
        let (directory, stem) = split_file(&self.file);
        let children_directory = match self.ownership {
            DirectoryOwnership::Owner => directory.to_owned(),
            DirectoryOwnership::Named => join(directory, stem),
        };
        Placement {
            module: self.module.clone(),
            file: &self.file,
            ancestry: &self.ancestry,
            attribute_directory: directory.to_owned(),
            children_directory,
        }
    }
}

/// Where the modules declared by one module body are admitted.
struct Placement<'walk> {
    module: ModulePath,
    file: &'walk str,
    ancestry: &'walk [String],
    /// The directory a `#[path]` on a file child starts from: the file's
    /// own directory, or inside an inline module that module's directory.
    attribute_directory: String,
    children_directory: String,
}

impl CrateModules {
    /// Builds the tree from `sources`, keyed by repository-relative path.
    pub(super) fn load(
        sources: &BTreeMap<String, String>,
        root_file: &str,
        adapter_module: &str,
    ) -> Result<Self, ImportDirectionError> {
        let mut loaded = Self {
            modules: BTreeMap::new(),
            crate_aliases: BTreeSet::new(),
            adapter_module: ModulePath::root().child(adapter_module),
        };
        let mut pending = vec![PendingFile {
            module: ModulePath::root(),
            file: root_file.to_owned(),
            ownership: DirectoryOwnership::Owner,
            ancestry: Vec::new(),
        }];
        let mut loads = 0_usize;
        while let Some(next) = pending.pop() {
            loads = loads.saturating_add(1);
            if loads > MODULE_LOAD_BUDGET {
                return Err(ImportDirectionError::WalkBudgetExceeded {
                    limit: MODULE_LOAD_BUDGET,
                });
            }
            let text =
                sources
                    .get(&next.file)
                    .ok_or_else(|| ImportDirectionError::SourceMissing {
                        file: next.file.clone(),
                    })?;
            let source = scan_file(&next.file, text)?;
            if next.module == ModulePath::root() {
                loaded
                    .crate_aliases
                    .extend(source.crate_aliases.iter().cloned());
            }
            let placement = next.placement();
            loaded.admit(source, &placement, sources, &mut pending)?;
        }
        Ok(loaded)
    }

    fn admit(
        &mut self,
        source: ModuleSource,
        placement: &Placement<'_>,
        sources: &BTreeMap<String, String>,
        pending: &mut Vec<PendingFile>,
    ) -> Result<(), ImportDirectionError> {
        let mut children = BTreeSet::new();
        for ChildModule { name, body } in source.children {
            let module = placement.module.child(&name);
            let children_directory = join(&placement.children_directory, &name);
            children.insert(name.clone());
            match body {
                // The adapter module is one ownership boundary whether its
                // body is a file or inline: recorded, never admitted.
                ChildBody::Inline(_) | ChildBody::File { .. } if module == self.adapter_module => {}
                ChildBody::Inline(inline) => {
                    let inner = Placement {
                        module,
                        file: placement.file,
                        ancestry: placement.ancestry,
                        attribute_directory: children_directory.clone(),
                        children_directory,
                    };
                    self.admit(inline, &inner, sources, pending)?;
                }
                ChildBody::File { path_attribute } => {
                    pending.push(child_file(placement, &name, path_attribute, sources)?);
                }
            }
        }
        let module = Module {
            file: placement.file.to_owned(),
            imports: source.imports,
            references: source.references,
            identifiers: source.identifiers,
            children,
            includes_source: source.includes_source,
        };
        self.insert(&placement.module, module)
    }

    /// Admits a module once per file. Declarations twinned by `cfg` in one
    /// file are read as one module, because `cfg` is never evaluated; the
    /// same module in two files has no single file to report and is refused.
    fn insert(&mut self, path: &ModulePath, module: Module) -> Result<(), ImportDirectionError> {
        match self.modules.entry(path.clone()) {
            Entry::Vacant(vacant) => {
                vacant.insert(module);
            }
            Entry::Occupied(mut twin) if twin.get().file == module.file => {
                let twin = twin.get_mut();
                twin.imports.extend(module.imports);
                twin.references.extend(module.references);
                twin.identifiers.extend(module.identifiers);
                twin.children.extend(module.children);
                twin.includes_source |= module.includes_source;
            }
            Entry::Occupied(_) => {
                return Err(ImportDirectionError::ModuleDeclaredTwice {
                    module: path.clone(),
                });
            }
        }
        Ok(())
    }
}

fn scan_file(file: &str, text: &str) -> Result<ModuleSource, ImportDirectionError> {
    let tokens = tokens(text).map_err(|source| ImportDirectionError::Token {
        file: file.to_owned(),
        source,
    })?;
    scan(&tokens).map_err(|source| ImportDirectionError::ModuleSource {
        file: file.to_owned(),
        source,
    })
}

/// Finds the one file that holds `mod name;` declared at `placement`, and
/// refuses a file that is already being loaded above the declaration.
fn child_file(
    placement: &Placement<'_>,
    name: &str,
    path_attribute: Option<String>,
    sources: &BTreeMap<String, String>,
) -> Result<PendingFile, ImportDirectionError> {
    let module = placement.module.child(name);
    if let Some(path) = path_attribute.as_ref().filter(|path| path.starts_with('/')) {
        return Err(ImportDirectionError::AbsoluteModulePath {
            declared_in: placement.file.to_owned(),
            module,
            path: path.clone(),
        });
    }
    let (file, ownership) =
        located(placement, name, path_attribute, sources).map_err(|candidates| {
            ImportDirectionError::ModuleFile {
                declared_in: placement.file.to_owned(),
                module: module.clone(),
                candidates,
            }
        })?;
    if file == placement.file || placement.ancestry.contains(&file) {
        return Err(ImportDirectionError::ModuleFileRepeats {
            declared_in: placement.file.to_owned(),
            module,
            file,
        });
    }
    let mut ancestry = placement.ancestry.to_vec();
    ancestry.push(placement.file.to_owned());
    Ok(PendingFile {
        module,
        file,
        ownership,
        ancestry,
    })
}

/// The file and directory ownership of `mod name;`, or the candidates of
/// which exactly one had to exist.
fn located(
    placement: &Placement<'_>,
    name: &str,
    path_attribute: Option<String>,
    sources: &BTreeMap<String, String>,
) -> Result<(String, DirectoryOwnership), Vec<String>> {
    if let Some(attribute) = path_attribute {
        return normalized(&join(&placement.attribute_directory, &attribute))
            .filter(|file| sources.contains_key(file))
            .map(|file| (file, DirectoryOwnership::Owner))
            .ok_or_else(|| vec![attribute]);
    }
    let candidates = default_candidates(&placement.children_directory, name);
    let mut present = candidates
        .iter()
        .filter(|(file, _)| sources.contains_key(file));
    match (present.next(), present.next()) {
        (Some(found), None) => Ok(found.clone()),
        _ => Err(candidates.into_iter().map(|(file, _)| file).collect()),
    }
}

/// The two files that may hold `mod name;` when no `#[path]` places it.
fn default_candidates(directory: &str, name: &str) -> [(String, DirectoryOwnership); 2] {
    [
        (
            join(directory, &format!("{name}.rs")),
            DirectoryOwnership::Named,
        ),
        (
            join(&join(directory, name), "mod.rs"),
            DirectoryOwnership::Owner,
        ),
    ]
}

/// Splits `dir/stem.rs` into its directory and stem.
fn split_file(file: &str) -> (&str, &str) {
    let (directory, name) = file.rsplit_once('/').unwrap_or(("", file));
    (directory, name.strip_suffix(".rs").unwrap_or(name))
}

fn join(directory: &str, name: &str) -> String {
    if directory.is_empty() {
        name.to_owned()
    } else {
        format!("{directory}/{name}")
    }
}

/// Resolves `.` and `..`; a path that climbs above the repository has no file.
fn normalized(path: &str) -> Option<String> {
    let mut segments = Vec::new();
    for segment in path.split('/') {
        match segment {
            "." | "" => {}
            ".." => {
                segments.pop()?;
            }
            name => segments.push(name),
        }
    }
    Some(segments.join("/"))
}
