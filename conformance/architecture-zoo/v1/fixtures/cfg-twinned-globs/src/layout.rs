pub struct LayoutId;
pub struct Clean;
mod plain { pub use crate::layout::Clean as Policy; }
mod gated { pub use crate::adapters::Policy; }
#[cfg(not(test))]
pub use plain::*;
#[cfg(test)]
pub use gated::*;
