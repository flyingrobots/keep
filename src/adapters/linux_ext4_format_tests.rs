//! Laws of the ext4 feature decision.

use std::cell::Cell;
use std::io;

use ext4_feature_request::Ext4Features;

use super::admit_observed;
use crate::adapters::filesystem_profile_refusal::FilesystemProfileRefusal as Refusal;

const EIO: i32 = 5;
const EPERM: i32 = 1;
const ENOTTY: i32 = 25;
const EOPNOTSUPP: i32 = 95;

/// The words that mke2fs 1.47 gives each format, as a writable mount holds
/// them, from the audit of flyingrobots/keep#479.
const fn features(compatible: u32, incompatible: u32) -> Ext4Features {
    Ext4Features {
        compatible,
        incompatible,
        read_only_compatible: 0,
    }
}

fn refusal(outcome: io::Result<()>) -> Option<Refusal> {
    outcome.err()?.get_ref()?.downcast_ref::<Refusal>().copied()
}

fn no_fallback() -> io::Result<()> {
    Err(io::Error::other("the fallback ran"))
}

#[test]
fn ext4_with_a_journal_in_use_is_admitted() {
    let outcome = admit_observed(Ok(features(0x0004, 0x0044)), no_fallback);

    assert!(outcome.is_ok(), "{outcome:?}");
}

#[test]
fn each_missing_feature_is_refused_with_the_observed_words() {
    let cases = [
        ("ext2", 0x0000, 0x0000),
        ("ext2 with extents, ext4 without a journal", 0x0000, 0x0040),
        ("ext3", 0x0004, 0x0004),
        ("ext4 mounted with noload", 0x0004, 0x0040),
        ("a recover bit without a journal", 0x0000, 0x0044),
    ];
    for (format, compatible, incompatible) in cases {
        let outcome = admit_observed(Ok(features(compatible, incompatible)), no_fallback);

        assert_eq!(
            refusal(outcome),
            Some(Refusal::Ext4FeaturesMissing {
                compatible,
                incompatible,
            }),
            "{format}"
        );
    }
}

#[test]
fn the_fallback_decides_when_the_kernel_does_not_know_the_request() {
    let ran = Cell::new(false);
    let outcome = admit_observed(Err(io::Error::from_raw_os_error(ENOTTY)), || {
        ran.set(true);
        Ok(())
    });

    assert!(outcome.is_ok(), "{outcome:?}");
    assert!(ran.get());
}

#[test]
fn any_other_failure_of_the_request_is_a_refusal_without_the_fallback() {
    for code in [EPERM, EIO, EOPNOTSUPP] {
        let outcome = admit_observed(Err(io::Error::from_raw_os_error(code)), || Ok(()));

        assert_eq!(
            refusal(outcome),
            Some(Refusal::Ext4FeaturesUnobserved { code: Some(code) })
        );
    }
}
