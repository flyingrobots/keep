//! An exact record that is not the expected record refuses with a nameable payload.
//!
//! Size: medium. Each law names its oracle. Both producers are covered: the
//! retention snapshot's selected-root read and store initialization's marker
//! stage. Delete when stronger public laws over the same two boundaries
//! assert the payload.

use std::error::Error;
use std::fs;
use std::io::ErrorKind;

use keep::{
    ExactRecordRefusal, FilesystemRetentionSnapshot, FilesystemRetentionSnapshotError,
    ReaderAttemptLimit, StoreExpectation,
};

use super::durable_fixture::{build, policy};

/// Oracle: a retained root is a regular file by the retention format, so a
/// directory under the selected root's name is a kind disagreement.
#[test]
fn a_directory_under_a_selected_root_name_refuses_by_kind_or_length() -> Result<(), Box<dyn Error>>
{
    let sandbox = build("refusal-payload-root-kind", &[b"retained"])?;
    let snapshot = FilesystemRetentionSnapshot::load(
        sandbox.path(),
        policy()?,
        ReaderAttemptLimit::DEFAULT,
        StoreExpectation::NoExpectation,
    )?;
    let namespace = snapshot
        .manifest()
        .and_then(|manifest| manifest.entries().first())
        .ok_or("the fixture retained no root")?
        .namespace();
    let roots = fs::read_dir(sandbox.path().join("retention/roots"))?
        .next()
        .ok_or("the fixture has no namespace directory")??
        .path();
    let root = fs::read_dir(&roots)?
        .next()
        .ok_or("the fixture has no root record")??
        .path();
    fs::remove_file(&root)?;
    fs::create_dir(&root)?;

    let refused = snapshot
        .retained_root(namespace)
        .err()
        .ok_or("a directory was read as a retained root")?;

    let FilesystemRetentionSnapshotError::Root { source } = &refused else {
        return Err(format!("expected a root refusal, observed {refused:?}").into());
    };
    assert_eq!(source.kind(), ErrorKind::InvalidData);
    assert_eq!(
        source
            .get_ref()
            .and_then(|payload| payload.downcast_ref::<ExactRecordRefusal>()),
        Some(&ExactRecordRefusal::KindOrLength),
        "expected the kind-or-length refusal, observed {source:?}"
    );
    Ok(())
}

#[cfg(feature = "repository-tasks")]
mod initialization {
    use std::cell::Cell;
    use std::error::Error;
    use std::fs;
    use std::io::ErrorKind;
    use std::rc::Rc;

    use keep::{
        ExactRecordRefusal, FilesystemStoreAdmission, StoreInitializationBoundary,
        StoreInitializationError, StoreInitializationPhase,
    };

    use super::super::durable_sandbox::TestDirectory;

    /// Oracle: initialization owns the inode it wrote as `FORMAT.next`, so a
    /// byte-equal copy renamed over that name is an identity disagreement.
    /// The observer makes a concurrent replacement deterministic; it runs
    /// the same phases as `FilesystemStoreAdmission::initialize`.
    #[test]
    fn a_replaced_marker_stage_refuses_by_kind_length_or_identity() -> Result<(), Box<dyn Error>> {
        let sandbox = TestDirectory::create("refusal-payload-marker-stage")?;
        let store = sandbox.path().join("store");
        fs::create_dir(&store)?;
        let stage = store.join("FORMAT.next");
        let copy = sandbox.path().join("copy");
        let replaced = Rc::new(Cell::new(false));
        let observed = Rc::clone(&replaced);

        let refused = FilesystemStoreAdmission::initialize_observed_for_repository_tasks(
            &store,
            Box::new(move |phase, boundary| {
                if (phase, boundary)
                    == (
                        StoreInitializationPhase::SynchronizeMarkerStage,
                        StoreInitializationBoundary::Before,
                    )
                {
                    fs::copy(&stage, &copy)?;
                    fs::rename(&copy, &stage)?;
                    observed.set(true);
                }
                Ok(())
            }),
        )
        .err()
        .ok_or("a replaced marker stage was admitted")?;

        assert!(replaced.get(), "the observer never replaced the stage");
        let StoreInitializationError::Io { phase, source } = &refused else {
            return Err(format!("expected a phase failure, observed {refused:?}").into());
        };
        assert_eq!(*phase, StoreInitializationPhase::SynchronizeMarkerStage);
        assert_eq!(source.kind(), ErrorKind::InvalidData);
        assert_eq!(
            source
                .get_ref()
                .and_then(|payload| payload.downcast_ref::<ExactRecordRefusal>()),
            Some(&ExactRecordRefusal::KindLengthOrIdentity),
            "expected the identity refusal, observed {source:?}"
        );
        Ok(())
    }
}
