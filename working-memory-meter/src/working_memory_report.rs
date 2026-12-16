//! This module owns the typed figures one measurement reports.

use crate::PhaseLabel;

/// The position of an event in a measurement's log, counted from zero.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct EventIndex(usize);

impl EventIndex {
    pub(crate) const fn new(index: usize) -> Self {
        Self(index)
    }

    /// The zero-based position.
    pub const fn get(self) -> usize {
        self.0
    }
}

/// The figures for one phase of a measured operation.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PhaseRow {
    pub(crate) label: PhaseLabel,
    pub(crate) first_event: EventIndex,
    pub(crate) working_high_water: usize,
    pub(crate) retained: usize,
}

impl PhaseRow {
    /// The phase's label.
    pub const fn label(&self) -> PhaseLabel {
        self.label
    }

    /// The index of the first event that belongs to the phase. For a phase
    /// started by a marker this is the marker's own event.
    pub const fn first_event(&self) -> EventIndex {
        self.first_event
    }

    /// The highest working memory reached while the phase was current,
    /// including transient blocks allocated in earlier phases and still live.
    pub const fn working_high_water(&self) -> usize {
        self.working_high_water
    }

    /// Bytes of the blocks allocated during the phase that survive the
    /// whole operation.
    pub const fn retained(&self) -> usize {
        self.retained
    }
}

/// What one measurement observed.
///
/// All figures are requested sizes (`Layout::size`), not allocator-rounded
/// capacities. A reallocation counts as a new block allocated before the
/// old one is freed, whatever the allocator did.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct WorkingMemoryReport {
    pub(crate) working_high_water: usize,
    pub(crate) high_water_event: Option<EventIndex>,
    pub(crate) composition: Vec<usize>,
    pub(crate) retained: usize,
    pub(crate) live_high_water: usize,
    pub(crate) preexisting_freed: usize,
    pub(crate) events: usize,
    pub(crate) phases: Vec<PhaseRow>,
}

impl WorkingMemoryReport {
    /// The largest number of blocks [`Self::composition`] lists.
    pub const COMPOSITION_BLOCKS: usize = 8;

    /// The maximum, over the operation, of the bytes of blocks it allocated
    /// that were live at that moment and freed before it returned.
    pub const fn working_high_water(&self) -> usize {
        self.working_high_water
    }

    /// The event at which the working high water was first reached, or
    /// `None` when the operation never held a transient block.
    pub const fn high_water_event(&self) -> Option<EventIndex> {
        self.high_water_event
    }

    /// Sizes of the largest transient blocks live at the high-water event,
    /// largest first, at most [`Self::COMPOSITION_BLOCKS`] of them.
    pub fn composition(&self) -> &[usize] {
        &self.composition
    }

    /// Bytes of the blocks allocated during the operation and still live
    /// when it returned.
    pub const fn retained(&self) -> usize {
        self.retained
    }

    /// The maximum bytes live at once among blocks allocated during the
    /// operation, transient and retained together. Frees of blocks that
    /// existed before the operation are never credited against it.
    pub const fn live_high_water(&self) -> usize {
        self.live_high_water
    }

    /// Bytes of blocks that existed before the operation and that it freed.
    pub const fn preexisting_freed(&self) -> usize {
        self.preexisting_freed
    }

    /// Events recorded, phase markers included.
    pub const fn events(&self) -> usize {
        self.events
    }

    /// One row per phase, in the order the phases started. The first row is
    /// the initial phase passed to [`crate::measure`].
    pub fn phases(&self) -> &[PhaseRow] {
        &self.phases
    }
}
