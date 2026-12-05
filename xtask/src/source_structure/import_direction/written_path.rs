//! This module owns a path exactly as a source file spells it.

/// Where resolution of a written path begins.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) enum PathAnchor {
    /// The path begins in the scope of the module that wrote it.
    Scope,
    /// The path begins with `::` and names a crate, never a local item.
    ExternPrelude,
}

/// A path as written, before any name in it is resolved.
#[derive(Clone, Debug, Eq, PartialEq)]
pub(super) struct WrittenPath {
    pub(super) anchor: PathAnchor,
    pub(super) segments: Vec<String>,
}

impl WrittenPath {
    /// The leading `length` segments, anchored like the whole path.
    pub(super) fn prefix(&self, length: usize) -> Self {
        Self {
            anchor: self.anchor,
            segments: self.segments.iter().take(length).cloned().collect(),
        }
    }
}
