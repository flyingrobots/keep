//! This module owns the request's number, its answer's layout and the call.

use std::io;
use std::os::fd::AsFd;

use rustix::ioctl::{Getter, Opcode, ioctl, opcode};

/// The three feature words of a mounted ext4 superblock, as the kernel holds
/// them in memory.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
#[repr(C)]
pub struct Ext4Features {
    /// `s_feature_compat`.
    pub compatible: u32,
    /// `s_feature_incompat`.
    pub incompatible: u32,
    /// `s_feature_ro_compat`.
    pub read_only_compatible: u32,
}

/// `struct ext4_tune_sb_params` of `include/uapi/linux/ext4.h`, 232 bytes.
///
/// Only the feature words have a name here. It consists of `u32` alone, so it
/// has no padding and every byte pattern is a valid value.
#[repr(C)]
struct Answer {
    _before: [u32; 16],
    features: Ext4Features,
    _after: [u32; 39],
}

/// `_IOR('f', 45, struct ext4_tune_sb_params)`.
const GET_TUNE_SB_PARAM: Opcode = opcode::read::<Answer>(b'f', 45);

/// Reads the feature words of the ext4 filesystem that holds `file`.
///
/// It needs no capability, and any open file or directory will do, except one
/// opened as a path only. The words describe the moment of the call. It blocks
/// no longer than a copy from kernel memory and allocates nothing.
///
/// # Errors
///
/// Returns the kernel's error unchanged. `ENOTTY` means that the request is not
/// known: the kernel is older, or another driver serves the filesystem.
pub fn read_features(file: impl AsFd) -> io::Result<Ext4Features> {
    // SAFETY: two promises are made here. `Getter::new`: the opcode is valid,
    // and `Answer` is what the kernel writes for it. The number encodes the size
    // of `Answer`, and ext4 answers only the number that encodes its own
    // structure's size, so the kernel writes exactly that many bytes, into the
    // `Answer` that `Getter` holds. `ioctl`: the request changes nothing. On
    // success ext4 has copied the complete structure, for which every byte
    // pattern is valid; on failure `Getter` returns no value. Another driver
    // that gives this number a meaning would have to keep to the encoded
    // direction and size as well; none is known for the type `f`.
    let answer = unsafe { ioctl(file, Getter::<GET_TUNE_SB_PARAM, Answer>::new()) }?;
    Ok(answer.features)
}

#[cfg(test)]
mod tests {
    use std::mem::{align_of, offset_of, size_of};

    use super::*;

    /// Oracle: the header of Linux v6.18 and v7.2.12, counted by hand.
    #[test]
    fn the_answer_has_the_layout_of_the_kernel_header() {
        assert_eq!(size_of::<Answer>(), 232);
        assert_eq!(align_of::<Answer>(), 4);
        assert_eq!(offset_of!(Answer, features.compatible), 64);
        assert_eq!(offset_of!(Answer, features.incompatible), 68);
        assert_eq!(offset_of!(Answer, features.read_only_compatible), 72);
    }

    /// Oracle: `_IOR` of `include/uapi/asm-generic/ioctl.h`: direction 2 in the
    /// top two bits, then the size, the type and the number.
    #[cfg(any(target_arch = "x86_64", target_arch = "aarch64"))]
    #[test]
    fn the_request_number_is_the_kernels() {
        assert_eq!(GET_TUNE_SB_PARAM, 0x80e8_662d);
    }
}
