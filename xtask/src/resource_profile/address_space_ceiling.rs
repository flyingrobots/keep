//! This module owns the address-space ceiling a profiled test may not exceed.

use std::fmt;
use std::num::NonZeroU64;

use super::error::ResourceProfileError;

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
                argument: "ceiling",
                observed: Some(raw.to_owned()),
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
