//! This module owns the public namespace of Keep's adapter conformance
//! suites: the laws an adapter author runs against their own
//! implementation of a Keep port.
//!
//! The module exists only with the `adapter-conformance` feature. The
//! feature adds this namespace and changes nothing else: identity,
//! encoding, verification and durability behave the same with it on or
//! off.
//!
//! Each law family is one module here, owned by the port it tests, with
//! its own types and its own suite version. A family is added as a sibling
//! module, so an existing family's path does not move.
//!
//! - [`read_laws`]: the read half of the content-store port,
//!   [`ContentReads`](crate::ContentReads).

pub use crate::store::read_laws;
