//! This module owns the crate-relative identity of a module.

use std::fmt;

/// A module's path below the crate root; the root itself is empty.
#[derive(Clone, Debug, Default, Eq, Ord, PartialEq, PartialOrd)]
pub(crate) struct ModulePath(Vec<String>);

impl ModulePath {
    pub(super) const fn root() -> Self {
        Self(Vec::new())
    }

    pub(super) const fn from_segments(segments: Vec<String>) -> Self {
        Self(segments)
    }

    pub(super) fn segments(&self) -> &[String] {
        &self.0
    }

    pub(super) fn child(&self, name: &str) -> Self {
        let mut segments = self.0.clone();
        segments.push(name.to_owned());
        Self(segments)
    }

    /// The ancestor `levels` above, or `None` above the crate root.
    pub(super) fn ancestor(&self, levels: usize) -> Option<Self> {
        let kept = self.0.len().checked_sub(levels)?;
        Some(Self(self.0.iter().take(kept).cloned().collect()))
    }

    /// The top-level module this path lies in; `None` for the root.
    pub(super) fn top_level(&self) -> Option<&str> {
        self.0.first().map(String::as_str)
    }
}

impl fmt::Display for ModulePath {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("crate")?;
        for segment in &self.0 {
            write!(formatter, "::{segment}")?;
        }
        Ok(())
    }
}
