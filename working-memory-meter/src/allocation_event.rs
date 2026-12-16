//! This module owns the vocabulary of recorded events and their encoding in
//! log slots.

use crate::event_log::EVENT_WORDS;

const ALLOCATED: usize = 1;
const FREED: usize = 2;
const REALLOCATED: usize = 3;
const PHASE_STARTED: usize = 4;

/// One recorded heap event, in program order on the recording thread.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum AllocationEvent {
    /// A block of `size` bytes was allocated at `address`.
    Allocated { address: usize, size: usize },
    /// The block at `address`, of `size` bytes, was freed.
    Freed { address: usize, size: usize },
    /// A block was reallocated. Analysis models this as an allocation of the
    /// new block followed by a free of the old one, whatever the allocator
    /// actually did, so figures do not depend on in-place growth.
    Reallocated {
        old_address: usize,
        old_size: usize,
        new_address: usize,
        new_size: usize,
    },
    /// The operation entered the phase with this index in the marker.
    PhaseStarted { phase: usize },
}

impl AllocationEvent {
    /// The slot words for this event.
    pub(super) const fn encode(self) -> [usize; EVENT_WORDS] {
        match self {
            Self::Allocated { address, size } => [ALLOCATED, address, size, 0, 0],
            Self::Freed { address, size } => [FREED, address, size, 0, 0],
            Self::Reallocated {
                old_address,
                old_size,
                new_address,
                new_size,
            } => [REALLOCATED, old_address, old_size, new_address, new_size],
            Self::PhaseStarted { phase } => [PHASE_STARTED, phase, 0, 0, 0],
        }
    }

    /// The event encoded in `words`, or `None` for a slot no event wrote.
    pub(super) const fn decode(words: [usize; EVENT_WORDS]) -> Option<Self> {
        let [kind, first, second, third, fourth] = words;
        match kind {
            ALLOCATED => Some(Self::Allocated {
                address: first,
                size: second,
            }),
            FREED => Some(Self::Freed {
                address: first,
                size: second,
            }),
            REALLOCATED => Some(Self::Reallocated {
                old_address: first,
                old_size: second,
                new_address: third,
                new_size: fourth,
            }),
            PHASE_STARTED => Some(Self::PhaseStarted { phase: first }),
            _ => None,
        }
    }
}
