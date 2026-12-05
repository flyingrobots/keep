//! This module owns the import-direction law for core and port modules.
//!
//! The content-store port, the pipeline and the shared read core must not
//! name an adapter-owned item: neither a `crate::adapters` path nor any other
//! name that resolves into that module, such as a crate-root re-export, a
//! rename, a glob or a `super::` path. The reference store is one of those
//! adapters: it lives in `src/adapters/reference`, so a governed module that
//! names one of its items is refused like any other.
//!
//! The law is a tripwire, not a proof. I land it to catch an inward
//! dependency that a contributor writes by accident: a plain, renamed,
//! grouped or glob import, a `super::` or inline path, a re-export chain, in
//! production or test code. It resolves names without namespaces, macro
//! expansion or an item table, so it can be evaded deliberately. A guarantee
//! would have to come from the compiler, for example by putting the core
//! and port modules in their own crate.
//!
//! Test modules are governed like any other. The law evaluates no `cfg`, so
//! it cannot tell test code apart reliably, and a core test that needs an
//! adapter type is the same inward-dependency debt as the code it tests.
//!
//! The law reads source text with its own lexer and `use`-tree resolver,
//! because no Rust parser is in this crate's dependency graph. It refuses a
//! fixed set of constructs with a typed error instead of guessing: an
//! unterminated comment or literal, a `use` item that is not a use tree,
//! unbalanced braces, a module without exactly one file, a module whose
//! file is already being loaded above it, `#[path]` on an inline module, a
//! source that is not bounded UTF-8, resolution nested past 16 lookups or
//! 16 chained globs, a `use` item that expands past 4,096 path segments, an
//! absolute `#[path]`, a walk that reads more than 2,000 module files, a
//! resolution that spends more than 1,000 lookups, and `include!` or an
//! import of it in a governed module. Depth is bounded by the nesting
//! limits and work by the two budgets; nothing is memoised. It does not refuse everything it
//! cannot resolve. A raw identifier denotes its plain name and is never a
//! keyword.
//!
//! Known blind spots, not claimed to be complete: an import produced by
//! expanding a macro defined outside the governed module; anything
//! `include!` splices into an ungoverned module; a type alias that is
//! generic, local to a block, or wraps the adapter type in another type; a
//! re-export in an ungoverned module that shares its name with a child
//! module there; `include` re-exported by an ungoverned module.
//! Known false positives: an identifier that equals an adapter-owned name
//! a glob could supply is reported even when a local shadows it, and a glob
//! over an adapter item makes other files that name things through that
//! module report them too. `rationale.md` beside this file records the
//! decision, the refusals that reach ungoverned modules, and the accepted
//! absence of a fuzz target.

mod crate_modules;
mod import_direction_error;
mod module_path;
mod module_source;
mod name_resolution;
mod rust_token;
mod string_escape;
mod use_tree;
mod written_path;

use std::collections::{BTreeMap, BTreeSet};
use std::io::Read;

use crate::repository_file::RepositoryRoot;

use super::architectural_exception::ArchitecturalException;
use super::exception_ratchet::AdmittedRegister;
use super::repository_path::RepositoryPath;
use super::source_error::SourceStructureError;
use crate_modules::{CrateModules, Module};
use import_direction_error::AdapterImport;
pub(crate) use import_direction_error::ImportDirectionError;
use module_path::ModulePath;
use name_resolution::{
    GlobNames, RESOLUTION_DEPTH_LIMIT, RESOLUTION_LOOKUP_BUDGET, ResolutionRefusal,
};
use use_tree::ImportBinding;
use written_path::WrittenPath;

/// The file whose `mod` declarations root the crate's module tree.
const CRATE_ROOT_FILE: &str = "src/lib.rs";
/// The directory whose Rust sources belong to the crate.
const CRATE_SOURCE_PREFIX: &str = "src/";
/// The top-level module whose items no governed module may name.
const ADAPTER_MODULE: &str = "adapters";
/// The top-level modules that must depend inward.
const GOVERNED_MODULES: [&str; 3] = ["authenticated_read", "pipeline", "store"];
/// The name reported for a glob that reaches adapter names it cannot list.
const UNBOUNDED_GLOB: &str = "*";
/// Sources are held in memory while the tree resolves; none approaches this.
const SOURCE_BYTE_LIMIT: u64 = 1 << 20;

/// Selects the crate's own sources from the admitted source inventory.
pub(super) fn crate_sources(modules: &[RepositoryPath]) -> Vec<RepositoryPath> {
    modules
        .iter()
        .filter(|path| {
            path.as_str().starts_with(CRATE_SOURCE_PREFIX)
                && path.as_path().extension().is_some_and(|kind| kind == "rs")
        })
        .cloned()
        .collect()
}

/// Reads the crate sources and holds them to the law and the admitted
/// exception register.
pub(super) fn check(
    source_root: &RepositoryRoot,
    crate_sources: &[RepositoryPath],
    register: AdmittedRegister<'_>,
) -> Result<(), SourceStructureError> {
    let mut sources = BTreeMap::new();
    for relative in crate_sources {
        let text = read_source(source_root, relative)?;
        sources.insert(relative.as_str().to_owned(), text);
    }
    let observed = observed_adapter_imports(&sources)?;
    admit(&observed, register)?;
    Ok(())
}

fn read_source(
    source_root: &RepositoryRoot,
    relative: &RepositoryPath,
) -> Result<String, SourceStructureError> {
    let source = super::admit_regular(source_root, relative.as_path(), None)?;
    let mut bytes = Vec::new();
    source
        .file()
        .take(SOURCE_BYTE_LIMIT.saturating_add(1))
        .read_to_end(&mut bytes)
        .map_err(|error| SourceStructureError::Inspect {
            path: source.path().to_owned(),
            source: error,
        })?;
    source.verify_current(source_root)?;
    Ok(source_text(relative.as_str(), bytes)?)
}

/// Admits the bytes read for `file` as bounded UTF-8 source text.
fn source_text(file: &str, bytes: Vec<u8>) -> Result<String, ImportDirectionError> {
    let file = file.to_owned();
    if u64::try_from(bytes.len()).map_or(true, |length| length > SOURCE_BYTE_LIMIT) {
        return Err(ImportDirectionError::SourceTooLarge {
            file,
            maximum: SOURCE_BYTE_LIMIT,
        });
    }
    String::from_utf8(bytes).map_err(|_| ImportDirectionError::SourceEncoding { file })
}

/// Every adapter-owned name a governed module writes, by file.
pub(super) fn observed_adapter_imports(
    sources: &BTreeMap<String, String>,
) -> Result<BTreeSet<AdapterImport>, ImportDirectionError> {
    let modules = CrateModules::load(sources, CRATE_ROOT_FILE, ADAPTER_MODULE)?;
    require_declared_modules(&modules)?;
    let mut observed = BTreeSet::new();
    let governed = modules.modules.iter().filter(|(path, _)| {
        path.top_level()
            .is_some_and(|top| GOVERNED_MODULES.contains(&top))
    });
    for (path, module) in governed {
        if module.includes_source {
            return Err(ImportDirectionError::IncludedSource {
                file: module.file.clone(),
            });
        }
        let names = adapter_names(&modules, path, module)?;
        observed.extend(names.into_iter().map(|name| AdapterImport {
            file: module.file.clone(),
            name,
        }));
    }
    Ok(observed)
}

/// Refuses a crate whose root no longer declares the adapter module or a
/// governed module, where the law would otherwise pass over nothing.
fn require_declared_modules(modules: &CrateModules) -> Result<(), ImportDirectionError> {
    let declared = |module: &'static str| {
        modules
            .modules
            .get(&ModulePath::root())
            .is_some_and(|root| root.children.contains(module))
    };
    if !declared(ADAPTER_MODULE) {
        return Err(ImportDirectionError::AdapterModuleMissing {
            module: ADAPTER_MODULE,
        });
    }
    GOVERNED_MODULES
        .into_iter()
        .find(|module| !declared(module))
        .map_or(Ok(()), |module| {
            Err(ImportDirectionError::GovernedModuleMissing { module })
        })
}

/// The adapter-owned names one module writes in imports, paths and globs.
fn adapter_names(
    modules: &CrateModules,
    path: &ModulePath,
    module: &Module,
) -> Result<BTreeSet<String>, ImportDirectionError> {
    let refused = |written: &WrittenPath, refusal: ResolutionRefusal| {
        let file = module.file.clone();
        let path = written.segments.join("::");
        match refusal {
            ResolutionRefusal::TooDeep => ImportDirectionError::ResolutionTooDeep {
                file,
                path,
                maximum: RESOLUTION_DEPTH_LIMIT,
            },
            ResolutionRefusal::OverBudget => ImportDirectionError::ResolutionBudgetExceeded {
                file,
                path,
                limit: RESOLUTION_LOOKUP_BUDGET,
            },
        }
    };
    let mut names = BTreeSet::new();
    let written = module
        .imports
        .iter()
        .map(|import| &import.path)
        .chain(&module.references);
    for written in written {
        let name = modules
            .adapter_owned_name(path, written)
            .map_err(|refusal| refused(written, refusal))?;
        names.extend(name);
    }
    let globs = module
        .imports
        .iter()
        .filter(|import| import.binding == ImportBinding::Glob);
    for glob in globs {
        let bound = modules
            .glob_adapter_names(path, &glob.path)
            .map_err(|refusal| refused(&glob.path, refusal))?;
        match bound {
            GlobNames::Known(bound) => {
                names.extend(bound.intersection(&module.identifiers).cloned());
            }
            GlobNames::Unbounded => {
                names.insert(UNBOUNDED_GLOB.to_owned());
            }
        }
    }
    Ok(names)
}

/// Holds the observed imports to the admitted register, in both directions.
///
/// The register is an [`AdmittedRegister`], which only the exception ratchet
/// builds, so this law cannot be handed an unchecked list.
pub(super) fn admit(
    observed: &BTreeSet<AdapterImport>,
    register: AdmittedRegister<'_>,
) -> Result<(), ImportDirectionError> {
    let exceptions = register.exceptions();
    let listed = |import: &AdapterImport| {
        exceptions.iter().any(|exception| {
            exception.scope.file == import.file && exception.scope.name == import.name
        })
    };
    let occurs = |exception: &ArchitecturalException| {
        observed.iter().any(|import| {
            exception.scope.file == import.file && exception.scope.name == import.name
        })
    };
    let unlisted: Vec<AdapterImport> = observed
        .iter()
        .filter(|import| !listed(import))
        .cloned()
        .collect();
    let stale: Vec<ArchitecturalException> = exceptions
        .iter()
        .filter(|exception| !occurs(exception))
        .copied()
        .collect();
    if unlisted.is_empty() && stale.is_empty() {
        Ok(())
    } else {
        Err(ImportDirectionError::ExceptionsDisagree { unlisted, stale })
    }
}

#[cfg(test)]
mod tests;
