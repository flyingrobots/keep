//! This module owns the limits one profiled test launch enforces.

use std::num::NonZeroU64;
use std::time::Duration;

use super::address_space_ceiling::{AddressSpaceCeiling, MemoryCeiling};
use super::error::{ProfileArgument, ResourceProfileError};

/// The deadline and memory ceiling enforced on one profiled test.
#[derive(Clone, Copy)]
pub(crate) struct ProfileLimits {
    ceiling: MemoryCeiling,
    deadline: Duration,
}

impl ProfileLimits {
    /// Parses the launcher's positive millisecond deadline and its ceiling.
    pub(super) fn parse(deadline: &str, ceiling: &str) -> Result<Self, ResourceProfileError> {
        let milliseconds =
            deadline
                .parse::<NonZeroU64>()
                .map_err(|_| ResourceProfileError::InvalidArgument {
                    argument: ProfileArgument::Deadline,
                    observed: Some(deadline.to_owned()),
                })?;
        Ok(Self {
            ceiling: MemoryCeiling::parse(ceiling)?,
            deadline: Duration::from_millis(milliseconds.get()),
        })
    }

    /// Returns the declared memory ceiling.
    pub(crate) const fn ceiling(self) -> MemoryCeiling {
        self.ceiling
    }

    /// Returns the positive deadline covering the whole launch.
    pub(crate) const fn deadline(self) -> Duration {
        self.deadline
    }
}

/// The narrowest honest size class of one declared test's behaviour.
///
/// Both classes enforce a deadline, owned scratch state, a cleared
/// environment and an address-space ceiling. The small class additionally
/// promises no filesystem, process, thread or network use; nothing enforces
/// that promise yet, so it is a declaration and a recorded gap.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum ResourceClass {
    /// One process computing in memory.
    Small,
    /// One machine: owned scratch files and local child processes.
    Medium,
}

impl ResourceClass {
    /// Returns the stable name used in reports and the enforcement record.
    pub(crate) const fn name(self) -> &'static str {
        match self {
            Self::Small => "small",
            Self::Medium => "medium",
        }
    }

    /// Returns the limits this class enforces on each of its tests.
    pub(crate) const fn limits(self) -> ProfileLimits {
        match self {
            Self::Small => ProfileLimits {
                ceiling: MemoryCeiling::AddressSpace(AddressSpaceCeiling::SMALL_CLASS),
                deadline: Duration::from_secs(10),
            },
            Self::Medium => ProfileLimits {
                ceiling: MemoryCeiling::AddressSpace(AddressSpaceCeiling::MEDIUM_CLASS),
                deadline: Duration::from_mins(1),
            },
        }
    }
}
