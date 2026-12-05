//! Adapter-owned items. No governed module may reach anything defined here.
pub mod policy;
pub mod read;

pub use policy::Policy;
pub use read::ReadError;

pub fn verify_segment() {}

pub mod record;
