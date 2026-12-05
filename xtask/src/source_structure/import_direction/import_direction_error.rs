//! This module owns typed import-direction refusals and their diagnostics.

use std::fmt;

use crate::diagnostic::escaped_controls;

use super::super::architectural_exception::ArchitecturalException;
use super::module_path::ModulePath;
use super::module_source::ModuleSourceError;
use super::rust_token::RustTokenError;

/// An adapter-owned name written in a governed file.
#[derive(Clone, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub(crate) struct AdapterImport {
    /// Repository-relative path of the importing file.
    pub(crate) file: String,
    /// The adapter-owned name as the file writes it.
    pub(crate) name: String,
}

#[derive(Debug, Eq, PartialEq)]
pub(crate) enum ImportDirectionError {
    /// A module file the tree names is absent from the source inventory.
    SourceMissing {
        file: String,
    },
    /// A crate source exceeds the bound the law reads into memory.
    SourceTooLarge {
        file: String,
        maximum: u64,
    },
    /// A crate source is not valid UTF-8.
    SourceEncoding {
        file: String,
    },
    Token {
        file: String,
        source: RustTokenError,
    },
    ModuleSource {
        file: String,
        source: ModuleSourceError,
    },
    /// `mod` names a module with no file, or with more than one.
    ModuleFile {
        declared_in: String,
        module: ModulePath,
        /// The files that could hold the module; exactly one must exist.
        candidates: Vec<String>,
    },
    ModuleDeclaredTwice {
        module: ModulePath,
    },
    /// `mod` would load a file that is already being loaded above it, which
    /// would never end.
    ModuleFileRepeats {
        declared_in: String,
        module: ModulePath,
        file: String,
    },
    /// `#[path]` names an absolute path, which lies outside the repository.
    AbsoluteModulePath {
        declared_in: String,
        module: ModulePath,
        path: String,
    },
    /// The module walk read more module files than its budget admits.
    WalkBudgetExceeded {
        limit: usize,
    },
    /// Resolving a path spent more lookups than its budget admits.
    ResolutionBudgetExceeded {
        file: String,
        /// The path as the file writes it.
        path: String,
        limit: usize,
    },
    /// Resolving a path nests more lookups than the law admits.
    ResolutionTooDeep {
        file: String,
        /// The path as the file writes it.
        path: String,
        maximum: usize,
    },
    /// A governed module invokes `include!`, whose source is never read, or
    /// imports an item named `include`, which cannot be told from the macro.
    IncludedSource {
        file: String,
    },
    /// A governed module is gone, so the law would pass over nothing.
    GovernedModuleMissing {
        module: &'static str,
    },
    /// The crate root no longer declares the adapter module the law forbids.
    AdapterModuleMissing {
        module: &'static str,
    },
    /// The observed adapter imports and the exception list disagree.
    ExceptionsDisagree {
        /// Observed imports that no exception lists.
        unlisted: Vec<AdapterImport>,
        /// Exceptions whose import no longer occurs.
        stale: Vec<ArchitecturalException>,
    },
}

impl fmt::Display for ImportDirectionError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::SourceMissing { file } => quoted(formatter, "crate source is missing: ", file),
            Self::SourceTooLarge { file, maximum } => {
                quoted(formatter, "crate source ", file)?;
                write!(formatter, " exceeds the {maximum}-byte import-scan bound")
            }
            Self::SourceEncoding { file } => quoted(formatter, "crate source is not UTF-8: ", file),
            Self::Token { file, source } => {
                quoted(formatter, "crate source ", file)?;
                write!(
                    formatter,
                    " has an unterminated {} opening at byte {}",
                    source.construct.label(),
                    source.offset
                )
            }
            Self::ModuleSource { file, source } => {
                quoted(formatter, "crate source ", file)?;
                write!(formatter, " has {}", source.label())
            }
            Self::ModuleFile {
                declared_in,
                module,
                candidates,
            } => module_file(formatter, declared_in, module, candidates),
            Self::ModuleFileRepeats {
                declared_in,
                module,
                file,
            } => {
                write!(formatter, "module `{module}` declared in ")?;
                quoted(formatter, "", declared_in)?;
                quoted(formatter, " loads ", file)?;
                formatter.write_str(", which is already being loaded above it")
            }
            Self::ResolutionTooDeep {
                file,
                path,
                maximum,
            } => {
                quoted(formatter, "resolving ", path)?;
                quoted(formatter, " in ", file)?;
                write!(formatter, " nests past {maximum} lookups")
            }
            Self::AbsoluteModulePath {
                declared_in,
                module,
                path,
            } => {
                write!(formatter, "module `{module}` declared in ")?;
                quoted(formatter, "", declared_in)?;
                quoted(formatter, " has the absolute path ", path)?;
                formatter.write_str(", which the law does not follow")
            }
            Self::WalkBudgetExceeded { limit } => {
                write!(
                    formatter,
                    "module tree loads more than {limit} module files"
                )
            }
            Self::ResolutionBudgetExceeded { file, path, limit } => {
                quoted(formatter, "resolving ", path)?;
                quoted(formatter, " in ", file)?;
                write!(formatter, " takes more than {limit} lookups")
            }
            Self::ModuleDeclaredTwice { module } => {
                write!(formatter, "module `{module}` is declared more than once")
            }
            Self::IncludedSource { file } => {
                quoted(formatter, "governed source ", file)?;
                formatter.write_str(
                    " invokes `include!` or imports an item named `include`; the law \
                     refuses both, because it cannot read spliced source or tell such \
                     an item from the macro",
                )
            }
            Self::GovernedModuleMissing { module } => write!(
                formatter,
                "import-direction law governs `crate::{module}`, which the crate no longer declares"
            ),
            Self::AdapterModuleMissing { module } => write!(
                formatter,
                "import-direction law forbids `crate::{module}`, which the crate no longer declares"
            ),
            Self::ExceptionsDisagree { unlisted, stale } => {
                exceptions_disagree(formatter, unlisted, stale)
            }
        }
    }
}

impl std::error::Error for ImportDirectionError {}

fn quoted(formatter: &mut fmt::Formatter<'_>, prefix: &str, text: &str) -> fmt::Result {
    write!(formatter, "{prefix}`")?;
    escaped_controls(formatter, text)?;
    formatter.write_str("`")
}

fn module_file(
    formatter: &mut fmt::Formatter<'_>,
    declared_in: &str,
    module: &ModulePath,
    candidates: &[String],
) -> fmt::Result {
    write!(formatter, "module `{module}` declared in ")?;
    quoted(formatter, "", declared_in)?;
    formatter.write_str(" must have exactly one of")?;
    for candidate in candidates {
        quoted(formatter, " ", candidate)?;
    }
    Ok(())
}

fn exceptions_disagree(
    formatter: &mut fmt::Formatter<'_>,
    unlisted: &[AdapterImport],
    stale: &[ArchitecturalException],
) -> fmt::Result {
    formatter.write_str("core and port modules must not name adapter-owned items")?;
    for import in unlisted {
        quoted(formatter, "; ", &import.file)?;
        quoted(formatter, " names adapter-owned ", &import.name)?;
    }
    for exception in stale {
        quoted(formatter, "; stale exception: ", exception.scope.file)?;
        quoted(formatter, " no longer names ", exception.scope.name)?;
        let fields = [
            (" (owner ", exception.owner),
            (", retirement issue ", exception.retirement_issue),
            (", decision record ", exception.approving_adr),
            (", rationale: ", exception.rationale),
        ];
        for (label, field) in fields {
            formatter.write_str(label)?;
            escaped_controls(formatter, field)?;
        }
        formatter.write_str(")")?;
    }
    Ok(())
}
