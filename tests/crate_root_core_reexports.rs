//! Core-owned names reach the crate root from the module that defines them.
//!
//! The crate root is the only public path to `SegmentDigest` and
//! `RetentionViewCoordinates`, because `adapters` is a private module. These
//! laws hold the route (not through `adapters`) and the identity (the root
//! name is the type the public API reports).

use keep::{AdmittedSegment, VerificationRefusal, VerificationSubject};
use std::any::TypeId;
use std::error::Error;
use std::fs;
use std::path::Path;

/// Each core-owned name with the file outside `src/adapters` that defines it.
const CORE_OWNED: [(&str, &str); 2] = [
    ("SegmentDigest", "src/segment_digest.rs"),
    (
        "RetentionViewCoordinates",
        "src/retention/view_coordinates.rs",
    ),
];

/// The identifiers a `pub use adapters::` statement brings to the crate root.
fn adapter_leaves(statement: &str) -> Option<Vec<&str>> {
    let (_, leaves) = statement.split_once("pub use adapters::")?;
    Some(
        leaves
            .split(|character: char| !(character.is_alphanumeric() || character == '_'))
            .filter(|leaf| !leaf.is_empty())
            .collect(),
    )
}

// Size: small (reads two checked-in sources). Oracle: specified, issue #280:
// neither name is a leaf of any `pub use adapters::` statement in `src/lib.rs`.
// This reads source text, so it cannot see a route through a macro or a glob;
// the crate has neither at the root today.
// Delete when the import-direction law derives ownership itself (#288, #292).
#[test]
fn the_crate_root_takes_no_core_owned_name_from_adapters() -> Result<(), Box<dyn Error>> {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let crate_root = fs::read_to_string(root.join("src/lib.rs"))?;
    let statements: Vec<Vec<&str>> = crate_root.split(';').filter_map(adapter_leaves).collect();
    assert!(
        !statements.is_empty(),
        "found no `pub use adapters::` statement in src/lib.rs; the law has no witness"
    );
    for (name, definition) in CORE_OWNED {
        assert!(
            !definition.starts_with("src/adapters/"),
            "{definition} is adapter-owned; `{name}` does not belong in this law"
        );
        let source = fs::read_to_string(root.join(definition))?;
        assert!(
            source.contains(&format!("pub struct {name}")),
            "{definition} no longer defines `{name}`; update the law to its owner"
        );
        let routed = statements
            .iter()
            .filter(|leaves| leaves.contains(&name))
            .count();
        assert_eq!(
            routed,
            0,
            "{routed} of {} `pub use adapters::` statements in src/lib.rs name `{name}`, \
             which {definition} defines; re-export it from its owner",
            statements.len()
        );
    }
    Ok(())
}

/// The type a by-reference accessor returns.
fn returned_by<Receiver, Returned: 'static>(_: fn(&Receiver) -> Returned) -> TypeId {
    TypeId::of::<Returned>()
}

/// The type a projection yields when it matches.
fn projected_by<Whole, Part: 'static>(_: fn(Whole) -> Option<Part>) -> TypeId {
    TypeId::of::<Part>()
}

// Size: small. Oracle: specified, issue #280: `keep::SegmentDigest` resolves
// as before. The public API reports the type in two places that do not go
// through the root re-export: an adapter accessor and a core subject field.
#[test]
fn the_root_segment_digest_is_the_type_the_public_api_reports() {
    let root_name = TypeId::of::<keep::SegmentDigest>();
    assert_eq!(
        returned_by::<AdmittedSegment<'static>, _>(AdmittedSegment::digest),
        root_name,
        "`AdmittedSegment::digest` must return `keep::SegmentDigest`"
    );
    assert_eq!(
        projected_by(|subject: VerificationSubject| {
            if let VerificationSubject::Segment { digest } = subject {
                Some(digest)
            } else {
                None
            }
        }),
        root_name,
        "`VerificationSubject::Segment::digest` must be `keep::SegmentDigest`"
    );
}

// Size: small. Oracle: specified, issue #280: `keep::RetentionViewCoordinates`
// resolves as before. The core refusal carries the type without going through
// the root re-export, and the root name still exposes both public fields.
#[test]
fn the_root_retention_view_coordinates_is_the_type_the_public_api_reports() {
    assert_eq!(
        projected_by(|refusal: VerificationRefusal| {
            if let VerificationRefusal::Ambiguous { candidates } = refusal {
                let [first, _] = *candidates;
                Some(first)
            } else {
                None
            }
        }),
        TypeId::of::<keep::RetentionViewCoordinates>(),
        "`VerificationRefusal::Ambiguous::candidates` must hold `keep::RetentionViewCoordinates`"
    );
    let absent = keep::RetentionViewCoordinates {
        catalog: None,
        retention: None,
    };
    assert_eq!(
        (absent.catalog, absent.retention),
        (None, None),
        "both head coordinates stay public fields of the root name"
    );
}
