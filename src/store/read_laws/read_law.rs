//! This module owns the names of the published read laws.

use std::fmt;

/// One of the published read laws.
///
/// Each variant names the law function that checks it.
#[non_exhaustive]
#[derive(Clone, Copy, Debug, Eq, Hash, Ord, PartialEq, PartialOrd)]
pub enum ReadLaw {
    /// A present blob reconstructs to exactly its bytes through both entry
    /// points, with equal receipts: [`reconstructs_exactly`](super::reconstructs_exactly).
    ReconstructsExactly,
    /// Every requested range emits exactly that slice, and a range past the
    /// end refuses as such with nothing written:
    /// [`ranges_exactly`](super::ranges_exactly).
    RangesExactly,
    /// An absent blob is reported absent and refused as absent with nothing
    /// written: [`absence_refuses`](super::absence_refuses).
    AbsenceRefuses,
}

impl ReadLaw {
    /// Returns the stable name of the law, which is the name of its function.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::ReconstructsExactly => "reconstructs_exactly",
            Self::RangesExactly => "ranges_exactly",
            Self::AbsenceRefuses => "absence_refuses",
        }
    }
}

impl fmt::Display for ReadLaw {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(self.name())
    }
}
