//! This module owns the address-space ceiling a profiled test may not exceed.

use std::fmt;
use std::num::NonZeroU64;

use rustix::process::{Resource, Rlimit, setrlimit};

use super::error::{ProfileArgument, ResourceProfileError};

/// A positive byte count bounding one process's total virtual address space.
///
/// The ceiling is enforced by the operating system, not observed afterwards:
/// the stage process lowers its own hard limit before it becomes the test
/// executable, and every descendant inherits that limit.
#[derive(Clone, Copy, Eq, PartialEq)]
pub(crate) struct AddressSpaceCeiling(u64);

impl AddressSpaceCeiling {
    /// The small-class ceiling: one gibibyte.
    pub(super) const SMALL_CLASS: Self = Self(1 << 30);
    /// The medium-class ceiling: four gibibytes.
    pub(super) const MEDIUM_CLASS: Self = Self(1 << 32);

    /// Returns the positive ceiling in bytes.
    pub(crate) const fn bytes(self) -> u64 {
        self.0
    }
}

impl fmt::Display for AddressSpaceCeiling {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "{}-byte", self.0)
    }
}

/// Whether a profile declares an address-space ceiling.
#[derive(Clone, Copy, Eq, PartialEq)]
pub(crate) enum MemoryCeiling {
    /// The operating system must refuse address space beyond this ceiling.
    AddressSpace(AddressSpaceCeiling),
    /// The profile makes no memory claim and applies no limit.
    Undeclared,
}

impl MemoryCeiling {
    const UNDECLARED: &'static str = "undeclared";

    /// Parses the stage and launcher argument form.
    pub(super) fn parse(raw: &str) -> Result<Self, ResourceProfileError> {
        if raw == Self::UNDECLARED {
            return Ok(Self::Undeclared);
        }
        raw.parse::<NonZeroU64>()
            .map(|bytes| Self::AddressSpace(AddressSpaceCeiling(bytes.get())))
            .map_err(|_| ResourceProfileError::InvalidArgument {
                argument: ProfileArgument::Ceiling,
                observed: Some(raw.to_owned()),
            })
    }

    /// Refuses a declared ceiling this platform cannot enforce.
    ///
    /// Only Linux is admitted. macOS accepts the `setrlimit` call shape but
    /// answers `EINVAL` when the address-space, data or resident-set limit is
    /// lowered, so a ceiling declared there would be a claim nothing enforces.
    pub(crate) const fn admit_platform(self) -> Result<(), ResourceProfileError> {
        match self {
            Self::AddressSpace(ceiling) if !cfg!(target_os = "linux") => {
                Err(ResourceProfileError::CeilingNotEnforceable { ceiling })
            }
            Self::AddressSpace(_) | Self::Undeclared => Ok(()),
        }
    }

    /// Lowers this process's soft and hard address-space limits to the ceiling.
    ///
    /// The hard limit cannot be raised again without privilege, so the test
    /// executable this process becomes, and every descendant, inherit it.
    pub(super) fn apply_to_current_process(self) -> Result<(), ResourceProfileError> {
        self.admit_platform()?;
        let Self::AddressSpace(ceiling) = self else {
            return Ok(());
        };
        let limit = Rlimit {
            current: Some(ceiling.bytes()),
            maximum: Some(ceiling.bytes()),
        };
        setrlimit(Resource::As, limit).map_err(|source| ResourceProfileError::CeilingRefused {
            ceiling,
            source: source.into(),
        })
    }

    /// Renders the exact form [`Self::parse`] admits.
    pub(super) fn argument(self) -> String {
        match self {
            Self::AddressSpace(ceiling) => ceiling.bytes().to_string(),
            Self::Undeclared => Self::UNDECLARED.to_owned(),
        }
    }
}
