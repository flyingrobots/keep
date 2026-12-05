//! This module owns the input classes of a generated history: which port
//! method a step calls, what kind of identity it names, where its range
//! lies, and how its output behaves.
//!
//! The classes exist so a history cannot be mostly one easy case. The
//! generator visits every lawful combination at least once before it draws
//! further shapes at random.

/// The port method a step calls.
#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub(super) enum OperationKind {
    /// `contains_blob`.
    ContainsBlob,
    /// `reconstruct`.
    Reconstruct,
    /// `reconstruct_layout`.
    ReconstructLayout,
    /// `read_range`.
    ReadRange,
    /// `read_layout_range`.
    ReadLayoutRange,
}

impl OperationKind {
    const ALL: [Self; 5] = [
        Self::ContainsBlob,
        Self::Reconstruct,
        Self::ReconstructLayout,
        Self::ReadRange,
        Self::ReadLayoutRange,
    ];

    /// Whether the method takes a byte range.
    pub(super) const fn takes_range(self) -> bool {
        matches!(self, Self::ReadRange | Self::ReadLayoutRange)
    }
}

/// What kind of identity a step names.
#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub(super) enum IdentityClass {
    /// The identity of a content both adapters hold.
    Stored,
    /// The well-formed identity of a real content neither adapter holds.
    Absent,
    /// A stored identity with one text coordinate changed.
    NearMiss,
}

impl IdentityClass {
    const ALL: [Self; 3] = [Self::Stored, Self::Absent, Self::NearMiss];
}

/// Where a requested range lies against its content of length `L`.
#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub(super) enum RangeClass {
    /// `[0, 0)`.
    EmptyAtStart,
    /// `[o, o)` with `0 < o < L`.
    EmptyInterior,
    /// `[L, L)`.
    EmptyAtEnd,
    /// Nonempty, touching neither end.
    Interior,
    /// Nonempty, with a chunk boundary strictly inside.
    ChunkStraddling,
    /// Nonempty, ending exactly at `L`.
    Suffix,
    /// `[0, L)` with `L > 0`.
    Whole,
    /// Starts at or before `L` and ends past it.
    PastEnd,
    /// `[o, o)` with `o > L`.
    EmptyPastEnd,
    /// Nonempty, starting past `L`.
    StartPastEnd,
    /// Ends exactly at the largest representable coordinate.
    CoordinateLimit,
}

impl RangeClass {
    const ALL: [Self; 11] = [
        Self::EmptyAtStart,
        Self::EmptyInterior,
        Self::EmptyAtEnd,
        Self::Interior,
        Self::ChunkStraddling,
        Self::Suffix,
        Self::Whole,
        Self::PastEnd,
        Self::EmptyPastEnd,
        Self::StartPastEnd,
        Self::CoordinateLimit,
    ];
}

/// How a step's output behaves.
#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub(super) enum SinkClass {
    /// Accepts everything.
    Unbounded,
    /// Reports no progress past a budget.
    Stalls,
    /// Returns an I/O error past a budget.
    Fails,
}

impl SinkClass {
    const ALL: [Self; 3] = [Self::Unbounded, Self::Stalls, Self::Fails];
}

/// The classes one step is drawn from.
#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub(super) struct StepShape {
    /// The port method.
    pub(super) kind: OperationKind,
    /// The identity class.
    pub(super) identity: IdentityClass,
    /// The range class, for the two range methods.
    pub(super) range: Option<RangeClass>,
    /// The output class, for every method that writes.
    pub(super) sink: Option<SinkClass>,
}

impl StepShape {
    /// Every lawful combination of classes, in a fixed order.
    pub(super) fn every() -> Vec<Self> {
        OperationKind::ALL
            .into_iter()
            .flat_map(|kind| {
                IdentityClass::ALL
                    .into_iter()
                    .flat_map(move |identity| Self::combinations(kind, identity))
            })
            .collect()
    }

    fn combinations(kind: OperationKind, identity: IdentityClass) -> Vec<Self> {
        ranges_of(kind)
            .into_iter()
            .flat_map(|range| {
                sinks_of(kind).into_iter().map(move |sink| Self {
                    kind,
                    identity,
                    range,
                    sink,
                })
            })
            .collect()
    }
}

fn ranges_of(kind: OperationKind) -> Vec<Option<RangeClass>> {
    if kind.takes_range() {
        RangeClass::ALL.into_iter().map(Some).collect()
    } else {
        vec![None]
    }
}

fn sinks_of(kind: OperationKind) -> Vec<Option<SinkClass>> {
    if kind == OperationKind::ContainsBlob {
        vec![None]
    } else {
        SinkClass::ALL.into_iter().map(Some).collect()
    }
}
