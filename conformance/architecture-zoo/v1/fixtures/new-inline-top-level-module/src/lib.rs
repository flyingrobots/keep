//! The architecture zoo base crate: a miniature of the layout the
//! import-direction law governs. Data for architecture checkers; no
//! workspace member compiles it.
extern crate self as keep;

pub mod adapters;
pub mod authenticated_read;
pub mod layout;
pub mod pipeline;
pub mod reference;
pub mod store;

pub use adapters::{Policy, ReadError};
pub use layout::LayoutId;
mod scratch {
    use crate::adapters::policy::Policy;
}
