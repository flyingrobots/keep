//! This module owns command-level error aggregation and stable diagnostics.

use std::error::Error;
use std::fmt;

use crate::benchmark_baseline::BenchmarkBaselineError;
use crate::changelog::ChangelogError;
use crate::diagnostic::escaped_controls;
use crate::documentation_integrity::DocumentationError;
use crate::durability_crash_matrix::DurabilityCrashMatrixError;
use crate::filesystem_campaign::FilesystemCampaignError;
use crate::fuzz_campaign::FuzzCampaignError;
use crate::fuzz_seed_corpus::FuzzSeedError;
use crate::golden_file_worldline::GoldenError;
use crate::protocol_conformance::ConformanceError;
use crate::resource_profile::ResourceProfileError;
use crate::source_structure::SourceStructureError;

pub(super) enum TaskError {
    BenchmarkBaseline(BenchmarkBaselineError),
    Changelog(ChangelogError),
    Conformance(ConformanceError),
    Documentation(DocumentationError),
    DurabilityCrashMatrix(DurabilityCrashMatrixError),
    FilesystemCampaign(FilesystemCampaignError),
    FuzzCampaign(FuzzCampaignError),
    FuzzSeed(FuzzSeedError),
    Golden(GoldenError),
    InvalidCommandEncoding,
    InvalidExtraArgumentEncoding,
    RepositoryRoot,
    ResourceProfile(ResourceProfileError),
    SourceStructure(SourceStructureError),
    UnexpectedArgument(String),
    UnknownCommand(String),
    Usage,
}

impl fmt::Debug for TaskError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Display::fmt(self, formatter)
    }
}

impl fmt::Display for TaskError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::BenchmarkBaseline(error) => write!(formatter, "{error}"),
            Self::Changelog(error) => write!(formatter, "{error}"),
            Self::Conformance(error) => write!(formatter, "{error}"),
            Self::Documentation(error) => write!(formatter, "{error}"),
            Self::DurabilityCrashMatrix(error) => write!(formatter, "{error}"),
            Self::FilesystemCampaign(error) => write!(formatter, "{error}"),
            Self::FuzzCampaign(error) => write!(formatter, "{error}"),
            Self::FuzzSeed(error) => write!(formatter, "{error}"),
            Self::Golden(error) => write!(formatter, "{error}"),
            Self::InvalidCommandEncoding => {
                formatter.write_str("xtask command is not valid Unicode")
            }
            Self::InvalidExtraArgumentEncoding => {
                formatter.write_str("unexpected xtask argument is not valid Unicode")
            }
            Self::RepositoryRoot => formatter.write_str("xtask manifest has no repository parent"),
            Self::ResourceProfile(error) => write!(formatter, "{error}"),
            Self::SourceStructure(error) => write!(formatter, "{error}"),
            Self::UnexpectedArgument(argument) => {
                formatter.write_str("unexpected xtask argument `")?;
                escaped_controls(formatter, argument)?;
                formatter.write_str("`")
            }
            Self::UnknownCommand(command) => {
                formatter.write_str("unknown xtask command `")?;
                escaped_controls(formatter, command)?;
                formatter.write_str("`")
            }
            Self::Usage => formatter.write_str(
                "usage: cargo xtask \
                 <benchmark-baseline|cdc-profile-conformance-check|changelog|\
                 chunk-id-conformance-check|conformance-check|\
                 documentation-integrity-check|documentation-policy-profile|\
                 documentation-refusal-check|\
                 durability-crash-matrix|filesystem-campaign|\
                 golden-file-worldline-check|\
                 prepare-fuzz-corpus|fuzz|\
                 source-structure-check|verify>",
            ),
        }
    }
}

impl Error for TaskError {
    fn source(&self) -> Option<&(dyn Error + 'static)> {
        match self {
            Self::BenchmarkBaseline(error) => Some(error),
            Self::Changelog(error) => Some(error),
            Self::Conformance(error) => Some(error),
            Self::Documentation(error) => Some(error),
            Self::DurabilityCrashMatrix(error) => Some(error),
            Self::FilesystemCampaign(error) => Some(error),
            Self::FuzzCampaign(error) => Some(error),
            Self::FuzzSeed(error) => Some(error),
            Self::Golden(error) => Some(error),
            Self::ResourceProfile(error) => Some(error),
            Self::SourceStructure(error) => Some(error),
            Self::InvalidCommandEncoding
            | Self::InvalidExtraArgumentEncoding
            | Self::RepositoryRoot
            | Self::UnexpectedArgument(_)
            | Self::UnknownCommand(_)
            | Self::Usage => None,
        }
    }
}

impl From<BenchmarkBaselineError> for TaskError {
    fn from(error: BenchmarkBaselineError) -> Self {
        Self::BenchmarkBaseline(error)
    }
}

impl From<ChangelogError> for TaskError {
    fn from(error: ChangelogError) -> Self {
        Self::Changelog(error)
    }
}

impl From<ConformanceError> for TaskError {
    fn from(error: ConformanceError) -> Self {
        Self::Conformance(error)
    }
}

impl From<DocumentationError> for TaskError {
    fn from(error: DocumentationError) -> Self {
        Self::Documentation(error)
    }
}

impl From<DurabilityCrashMatrixError> for TaskError {
    fn from(error: DurabilityCrashMatrixError) -> Self {
        Self::DurabilityCrashMatrix(error)
    }
}

impl From<FilesystemCampaignError> for TaskError {
    fn from(error: FilesystemCampaignError) -> Self {
        Self::FilesystemCampaign(error)
    }
}

impl From<FuzzCampaignError> for TaskError {
    fn from(error: FuzzCampaignError) -> Self {
        Self::FuzzCampaign(error)
    }
}

impl From<FuzzSeedError> for TaskError {
    fn from(error: FuzzSeedError) -> Self {
        Self::FuzzSeed(error)
    }
}

impl From<GoldenError> for TaskError {
    fn from(error: GoldenError) -> Self {
        Self::Golden(error)
    }
}

impl From<ResourceProfileError> for TaskError {
    fn from(error: ResourceProfileError) -> Self {
        Self::ResourceProfile(error)
    }
}

impl From<SourceStructureError> for TaskError {
    fn from(error: SourceStructureError) -> Self {
        Self::SourceStructure(error)
    }
}
