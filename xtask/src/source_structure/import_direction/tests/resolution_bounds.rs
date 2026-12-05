//! This module owns the laws for the depth bound and glob shadowing of
//! name resolution.

use super::{names, observed};

/// `layout` re-exports adapter-owned `Policy` as `A0`, then each `A(n)` as
/// `A(n + 1)`. Resolving `A(n)` nests `n + 1` lookups.
fn alias_chain(last: usize) -> String {
    let links: Vec<String> = (1..=last)
        .map(|link| {
            let previous = link.saturating_sub(1);
            format!("pub use self::A{previous} as A{link};\n")
        })
        .collect();
    let links = links.concat();
    format!("pub struct LayoutId;\npub use crate::adapters::Policy as A0;\n{links}")
}

#[test]
fn a_reexport_chain_of_sixteen_lookups_is_followed_to_the_adapter() {
    assert_eq!(
        observed(&[
            ("src/layout.rs", &alias_chain(15)),
            ("src/reference.rs", "use crate::layout::A15;\n")
        ]),
        names(&[("src/reference.rs", "A15")])
    );
}

#[test]
fn a_reexport_chain_of_seventeen_lookups_is_refused() {
    assert_eq!(
        observed(&[
            ("src/layout.rs", &alias_chain(16)),
            ("src/reference.rs", "use crate::layout::A16;\n")
        ]),
        names(&[(
            "refused",
            "resolving `crate::layout::A16` in `src/reference.rs` nests past 16 lookups"
        )])
    );
}

/// The facade's own `Policy` is clean and shadows the adapter-owned
/// `Policy` its glob over the crate root would otherwise supply.
#[test]
fn a_named_binding_shadows_a_glob_in_the_module_a_glob_reads() {
    let layout = "pub struct LayoutId;\npub struct Clean;\n\
        pub use crate::*;\npub use self::Clean as Policy;\n";
    let reference = "use crate::layout::*;\nfn f(_: Policy) {}\n";
    assert_eq!(
        observed(&[("src/layout.rs", layout), ("src/reference.rs", reference)]),
        names(&[])
    );
}

#[test]
fn a_glob_supplied_adapter_name_with_no_named_shadow_is_still_named() {
    let layout = "pub struct LayoutId;\npub use crate::*;\n";
    let reference = "use crate::layout::*;\nfn f(_: Policy) {}\n";
    assert_eq!(
        observed(&[("src/layout.rs", layout), ("src/reference.rs", reference)]),
        names(&[("src/reference.rs", "Policy")])
    );
}
