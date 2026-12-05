//! This module owns the golden Architecture Witness decoder seeds.

use super::{FuzzSeedError, Seed};

const CLEAN: &[u8] =
    include_bytes!("../../../conformance/architecture-witness/v1/clean.witness.json");
const VIOLATION: &[u8] =
    include_bytes!("../../../conformance/architecture-witness/v1/violation.witness.json");
const EXCEPTION: &[u8] =
    include_bytes!("../../../conformance/architecture-witness/v1/exception.witness.json");

const ESCAPED: &[u8] =
    include_bytes!("../../../conformance/architecture-witness/v1/escaped.witness.json");

pub(super) fn seeds() -> Result<Vec<Seed>, FuzzSeedError> {
    [
        ("clean", CLEAN),
        ("violation", VIOLATION),
        ("exception", EXCEPTION),
        ("escaped", ESCAPED),
    ]
    .into_iter()
    .map(|(name, content)| Seed::new("architecture_witness", name, content.to_vec()))
    .collect()
}
