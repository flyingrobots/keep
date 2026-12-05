//! This module owns the steps every history contains whatever its seed
//! draws: each port method asked about every identity the subjects give
//! rise to.
//!
//! Sampling one identity per class leaves a fault that touches one content,
//! or one form of near miss, to chance. So for every method the history
//! names every stored subject, every absent subject, and both near-miss
//! forms of every stored subject: the same digest claiming one more byte,
//! and the same length under another digest. Each step reads the whole
//! content into an unbounded output.

use std::error::Error;

use keep::{ByteLength, ByteOffset, ByteRange};

use super::history_generator::{GeneratedStep, call};
use super::near_miss_identity::{BLOB_LENGTH_STEP, LAYOUT_LENGTH_STEP, NearMiss, near_miss};
use super::output_sink::OutputSink;
use super::step_shape::{IdentityClass, OperationKind, RangeClass, SinkClass, StepShape};
use super::subjects::{ContentIdentity, Subject, Subjects};

/// The two near-miss forms of a blob identity, in enumeration order.
const BLOB_FORMS: [NearMiss; 2] = [
    NearMiss::LongerBy(BLOB_LENGTH_STEP),
    NearMiss::DigestDigit(0),
];
/// The two near-miss forms of a layout identity, in enumeration order.
const LAYOUT_FORMS: [NearMiss; 2] = [
    NearMiss::LongerBy(LAYOUT_LENGTH_STEP),
    NearMiss::DigestDigit(0),
];

/// Every method asked about every identity of `subjects`.
///
/// # Errors
///
/// Returns an error when a near miss cannot be formed.
pub(super) fn enumerated(subjects: &Subjects) -> Result<Vec<GeneratedStep>, Box<dyn Error>> {
    let mut steps = Vec::new();
    for kind in OperationKind::ALL {
        for (class, subject, identity) in identities(subjects, kind)? {
            steps.push(step(kind, class, subject, identity)?);
        }
    }
    Ok(steps)
}

/// One identity a method is asked about: its class, the subject it derives
/// from, and the identity named.
type NamedIdentity<'subjects> = (IdentityClass, &'subjects Subject, ContentIdentity);

fn identities(
    subjects: &Subjects,
    kind: OperationKind,
) -> Result<Vec<NamedIdentity<'_>>, Box<dyn Error>> {
    let held = subjects
        .stored
        .iter()
        .map(|subject| (IdentityClass::Stored, subject, subject.identity));
    let absent = subjects
        .absent
        .iter()
        .map(|subject| (IdentityClass::Absent, subject, subject.identity));
    let mut named = held.chain(absent).collect::<Vec<_>>();
    for subject in &subjects.stored {
        for form in 0..BLOB_FORMS.len() {
            named.push((IdentityClass::NearMiss, subject, near(kind, subject, form)?));
        }
    }
    Ok(named)
}

/// The stored identity with the coordinate the method reads changed.
fn near(
    kind: OperationKind,
    subject: &Subject,
    form: usize,
) -> Result<ContentIdentity, Box<dyn Error>> {
    let stored = subject.identity;
    let no_form = "no such near-miss form";
    Ok(if kind.names_layout() {
        ContentIdentity {
            target: stored.target,
            layout_id: near_miss(&stored.layout_id, *LAYOUT_FORMS.get(form).ok_or(no_form)?)?,
        }
    } else {
        ContentIdentity {
            target: near_miss(&stored.target, *BLOB_FORMS.get(form).ok_or(no_form)?)?,
            layout_id: stored.layout_id,
        }
    })
}

fn step(
    kind: OperationKind,
    identity: IdentityClass,
    subject: &Subject,
    named: ContentIdentity,
) -> Result<GeneratedStep, Box<dyn Error>> {
    let whole = ByteRange::new(ByteOffset::new(0), ByteLength::new(subject.length))?;
    let range = if subject.length == 0 {
        RangeClass::EmptyAtStart
    } else {
        RangeClass::Whole
    };
    let writes = kind != OperationKind::ContainsBlob;
    Ok(GeneratedStep {
        shape: StepShape {
            kind,
            identity,
            range: kind.takes_range().then_some(range),
            sink: writes.then_some(SinkClass::Unbounded),
        },
        operation: call(
            kind,
            named,
            kind.takes_range().then_some(whole),
            OutputSink::Unbounded,
        )?,
    })
}
