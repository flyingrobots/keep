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
///
/// At the crate root `adapters::`, `crate::adapters::` and `self::adapters::`
/// name the same module.
fn adapter_leaves(statement: &str) -> Option<Vec<String>> {
    let (_, path) = statement.split_once("pub use ")?;
    let path = path
        .strip_prefix("crate::")
        .or_else(|| path.strip_prefix("self::"))
        .unwrap_or(path);
    let leaves = path.strip_prefix("adapters::")?;
    Some(
        leaves
            .split(|character: char| !(character.is_alphanumeric() || character == '_'))
            .filter(|leaf| !leaf.is_empty())
            .map(str::to_owned)
            .collect(),
    )
}

/// The leaves of every statement in `source` that re-exports from `adapters`.
///
/// Everything from `//` to the end of a line is dropped first, so line, doc
/// and trailing comments re-export nothing. Block comments are not handled.
fn statements_from_adapters(source: &str) -> Vec<Vec<String>> {
    let code: Vec<&str> = source
        .lines()
        .map(|line| line.split_once("//").map_or(line, |(code, _)| code))
        .collect();
    code.join("\n")
        .split(';')
        .filter_map(adapter_leaves)
        .collect()
}

/// How many adapter re-export statements in `source` name `name`.
fn routed_through_adapters(source: &str, name: &str) -> usize {
    statements_from_adapters(source)
        .iter()
        .filter(|leaves| leaves.iter().any(|leaf| leaf == name))
        .count()
}

// Size: medium, because it reads the repository. Admitted resources: read-only
// access to three checked-in sources (`src/lib.rs` and the two files named in
// `CORE_OWNED`); no scratch state, network, child process or thread. No runner
// enforces that admission, a deadline or a memory ceiling for this target; the
// class is a reviewed declaration (enforcement profile gap, #238). The scan
// itself is held by the small case laws below, which take source text.
// Oracle: specified, issue #280: neither name is a leaf of any
// `pub use adapters::` statement in `src/lib.rs`, with or without a `crate::`
// or `self::` prefix.
// Blind spots, because this reads source text: a route through another root
// module that itself re-exports from `adapters`, through a macro, or through a
// glob (`pub use adapters::*`); a `pub use` inside a block comment is misread
// as a statement. The crate root has none of these today.
// Delete when the import-direction law derives ownership itself (#288, #292).
#[test]
fn the_crate_root_takes_no_core_owned_name_from_adapters() -> Result<(), Box<dyn Error>> {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let crate_root = fs::read_to_string(root.join("src/lib.rs"))?;
    let statements = statements_from_adapters(&crate_root);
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
        let routed = routed_through_adapters(&crate_root, name);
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

// Size: small. Oracle: specified, the Rust path grammar: `crate::adapters::`
// names the same module from the crate root as `adapters::`.
#[test]
fn a_route_spelled_from_the_crate_keyword_is_still_a_route() {
    assert_eq!(
        routed_through_adapters(
            "pub use crate::adapters::SegmentDigest as Digest;",
            "SegmentDigest"
        ),
        1,
        "`pub use crate::adapters::` takes the name from adapters"
    );
}

// Size: small. Oracle: specified, the Rust path grammar: at the crate root
// `self::adapters::` names the same module as `adapters::`.
#[test]
fn a_route_spelled_from_the_self_keyword_is_still_a_route() {
    assert_eq!(
        routed_through_adapters(
            "pub use self::adapters::{Other, SegmentDigest};",
            "SegmentDigest"
        ),
        1,
        "`pub use self::adapters::` takes the name from adapters"
    );
}

// Size: small. Oracle: specified: a comment re-exports nothing.
#[test]
fn a_comment_that_mentions_the_old_route_is_not_a_route() {
    let source = "// was: pub use adapters::SegmentDigest;\n\
                  /// See `pub use adapters::{SegmentDigest}`.\n\
                  pub use segment_digest::SegmentDigest; // not pub use adapters::SegmentDigest\n";
    assert_eq!(
        routed_through_adapters(source, "SegmentDigest"),
        0,
        "line, doc and trailing comments re-export nothing"
    );
}

// Size: small. Oracle: specified: skipping a comment must not skip the
// statement that follows it.
#[test]
fn a_route_after_a_comment_is_still_a_route() {
    let source = "// The adapters surface; see the note above.\n\
                  pub use adapters::{Other, SegmentDigest};\n";
    assert_eq!(
        routed_through_adapters(source, "SegmentDigest"),
        1,
        "the statement after a comment takes the name from adapters"
    );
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
