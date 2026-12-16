//! A Worldline catalog view that keeps moving refuses as ambiguous.
//!
//! Size: medium; production initialization and publication in owned sandboxes.
//! Oracle: the catalog and retention coordinates decoded from the `HEAD` and
//! `retention/HEAD` bytes of a store holding state A and of a store holding
//! states A and B. The schedule is deterministic at the public observation
//! port; it does not prove filesystem interleaving. Evidence for
//! `keep.verification.precise-refusal/v1`; delete only with that row.

use std::collections::VecDeque;
use std::error::Error;
use std::fs;
use std::io;
use std::num::NonZeroU32;
use std::path::Path;

use super::durable_fixture::build;
use super::durable_store_bytes::observe;
use super::durable_verification_laws::state;
use keep::{
    ChecksummedPublicationHead, ChecksummedRetentionHead, ReaderAttemptLimit,
    RetentionViewCoordinates, RetentionViewError, RetentionViewSource, VerificationError,
    VerificationRefusal, VerificationSource, collect_verification_view,
};

type TestResult<T> = Result<T, Box<dyn Error>>;

/// The coordinates a reader observes in the store at `root`.
fn observed_coordinates(root: &Path) -> TestResult<RetentionViewCoordinates> {
    let catalog_bytes = fs::read(root.join("HEAD"))?;
    let catalog = ChecksummedPublicationHead::decode(&catalog_bytes)?;
    let retention_bytes = fs::read(root.join("retention").join("HEAD"))?;
    let retention = ChecksummedRetentionHead::decode(&retention_bytes)?;
    Ok(RetentionViewCoordinates {
        catalog: Some((
            catalog.generation(),
            catalog.catalog_length(),
            catalog.catalog_digest(),
        )),
        retention: Some(*retention.head()),
    })
}

/// Replays observed coordinates around each load, as a publishing writer would.
struct MovingView {
    coordinates: VecDeque<RetentionViewCoordinates>,
}

impl RetentionViewSource for MovingView {
    type View = ();

    fn coordinates(&mut self) -> io::Result<RetentionViewCoordinates> {
        self.coordinates
            .pop_front()
            .ok_or_else(|| io::Error::other("observation schedule exhausted"))
    }

    fn load(&mut self) -> io::Result<Self::View> {
        Ok(())
    }
}

#[test]
fn a_moving_worldline_view_refuses_as_ambiguous_with_both_observed_coordinates() -> TestResult<()> {
    let [a, b] = [state("state-a")?, state("state-b")?];
    let before_store = build("verify-view-state-a", &[&a.bytes])?;
    let after_store = build("verify-view-states-ab", &[&a.bytes, &b.bytes])?;
    let before = observed_coordinates(before_store.path())?;
    let after = observed_coordinates(after_store.path())?;
    assert_ne!(before, after, "publishing state B must move the view");
    let witnesses = [observe(before_store.path())?, observe(after_store.path())?];
    let mut source = MovingView {
        coordinates: [before, after].into(),
    };
    let limit = ReaderAttemptLimit::new(NonZeroU32::new(1).ok_or("zero attempts")?);

    let error = collect_verification_view(&mut source, limit)
        .err()
        .ok_or("a moving Worldline view was certified")?;

    let VerificationError::Refused {
        refusal: VerificationRefusal::Ambiguous { candidates },
        source: Some(cause),
    } = error
    else {
        return Err(format!("expected Ambiguous, observed {error:?}").into());
    };
    assert_eq!(*candidates, [before, after], "both observed coordinates");
    assert!(
        matches!(
            *cause,
            VerificationSource::View(RetentionViewError::AttemptsExhausted { attempts: 1 })
        ),
        "the exhausted attempt limit must survive as the cause"
    );
    assert_eq!(
        [observe(before_store.path())?, observe(after_store.path())?],
        witnesses,
        "refusal leaves both stores' bytes unchanged"
    );
    Ok(())
}
