//! This module owns the replay of block lifetimes from a recorded log.
//!
//! Replaying the log in order yields, per event, the blocks that became live
//! and the blocks that stopped being live. A reallocation yields the new
//! block first and the old block second, whatever the allocator did, which
//! is the meter's allocator-independent model.

use std::collections::BTreeMap;

use crate::MeterRefusal;
use crate::allocation_event::AllocationEvent;

/// A block allocated during the operation.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Block {
    pub(super) size: usize,
    /// Still live when the operation returned.
    pub(super) survives: bool,
}

/// What one step of the replay did.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Effect {
    Admitted(Block),
    Retired(Block),
    /// A block that existed before the operation was freed.
    PreexistingFreed(usize),
    PhaseStarted(usize),
}

/// Up to two effects of one event, in model order.
pub(super) type Effects = [Option<Effect>; 2];

/// Which allocation events produced a block that survives the operation.
///
/// Indexed by event; `true` only at an `Allocated` or `Reallocated` event
/// whose block is still live after the last event.
pub(super) fn survivors(events: &[AllocationEvent]) -> Vec<bool> {
    let mut live: BTreeMap<usize, usize> = BTreeMap::new();
    for (index, event) in events.iter().enumerate() {
        match *event {
            AllocationEvent::Allocated { address, .. } => {
                live.insert(address, index);
            }
            AllocationEvent::Freed { address, .. } => {
                live.remove(&address);
            }
            AllocationEvent::Reallocated {
                old_address,
                new_address,
                ..
            } => {
                live.remove(&old_address);
                live.insert(new_address, index);
            }
            AllocationEvent::PhaseStarted { .. } => {}
        }
    }
    let mut survives = vec![false; events.len()];
    for index in live.into_values() {
        if let Some(flag) = survives.get_mut(index) {
            *flag = true;
        }
    }
    survives
}

/// The blocks allocated during the operation that are live at the current
/// point of the replay, keyed by address.
pub(super) struct LiveBlocks<'log> {
    blocks: BTreeMap<usize, Block>,
    survivors: &'log [bool],
}

impl<'log> LiveBlocks<'log> {
    pub(super) const fn new(survivors: &'log [bool]) -> Self {
        Self {
            blocks: BTreeMap::new(),
            survivors,
        }
    }

    /// Applies event `index` and returns its effects in model order.
    pub(super) fn apply(
        &mut self,
        index: usize,
        event: AllocationEvent,
    ) -> Result<Effects, MeterRefusal> {
        Ok(match event {
            AllocationEvent::Allocated { address, size } => {
                [Some(self.admit(index, address, size)?), None]
            }
            AllocationEvent::Freed { address, size } => {
                [Some(self.retire(index, address, size)?), None]
            }
            AllocationEvent::Reallocated {
                old_address,
                old_size,
                new_address,
                new_size,
            } => {
                // Remove the old block first so a move to the same address
                // cannot be mistaken for a reused address.
                let old = self.retire(index, old_address, old_size)?;
                [Some(self.admit(index, new_address, new_size)?), Some(old)]
            }
            AllocationEvent::PhaseStarted { phase } => [Some(Effect::PhaseStarted(phase)), None],
        })
    }

    /// Sizes of the live blocks that do not survive the operation.
    pub(super) fn transient_sizes(&self) -> impl Iterator<Item = usize> + '_ {
        self.blocks
            .values()
            .filter(|block| !block.survives)
            .map(|block| block.size)
    }

    fn admit(&mut self, index: usize, address: usize, size: usize) -> Result<Effect, MeterRefusal> {
        let survives = self.survivors.get(index).copied().unwrap_or(false);
        let block = Block { size, survives };
        if self.blocks.insert(address, block).is_some() {
            // The address is still live in the log, so its block was freed
            // where the meter does not record: another thread.
            return Err(MeterRefusal::UnrecordedFree { event: index });
        }
        Ok(Effect::Admitted(block))
    }

    fn retire(
        &mut self,
        index: usize,
        address: usize,
        size: usize,
    ) -> Result<Effect, MeterRefusal> {
        let Some(block) = self.blocks.remove(&address) else {
            return Ok(Effect::PreexistingFreed(size));
        };
        if block.size != size {
            return Err(MeterRefusal::InconsistentFree {
                event: index,
                allocated: block.size,
                freed: size,
            });
        }
        Ok(Effect::Retired(block))
    }
}
