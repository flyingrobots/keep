//! Reads the feature words of a mounted ext4 superblock.
//!
//! This crate contains one ioctl, `EXT4_IOC_GET_TUNE_SB_PARAM`, which upstream
//! Linux has from 6.18 on, and one safe function around it. ADR-0016 states why
//! no safe interface gives the same answer. What the words mean for a store is
//! decided by the caller: no admission policy, storage, identity or path
//! handling belongs here.

#![allow(
    unsafe_code,
    reason = "this dedicated crate owns the reviewed ext4 superblock request"
)]
#![deny(unsafe_op_in_unsafe_fn)]

#[cfg(target_os = "linux")]
mod request;
#[cfg(target_os = "linux")]
pub use request::{Ext4Features, read_features};
