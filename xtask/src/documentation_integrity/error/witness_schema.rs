//! This module owns the typed failures of witness schema validation.
//!
//! The adapter `scripts/documentation-tools/keep-witness-schema.mjs` answers
//! with one exit code and one report line per fixture. Each failure class
//! here is one way that answer can fail the check, so a schema that does not
//! compile, or a fixture the adapter cannot read, is never counted as the
//! rejection a fixture is listed with.

/// The outcome a witness schema fixture is listed with.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum SchemaVerdict {
    /// The adapter must report the fixture valid.
    Accepted,
    /// The adapter must report the fixture invalid.
    Rejected,
}

/// One way the witness schema validation failed.
#[derive(Debug)]
pub(crate) enum WitnessSchemaFailure {
    /// The adapter judged a listed fixture with the other verdict.
    Outcome {
        /// The repository-relative fixture path.
        path: &'static str,
        /// The listed outcome.
        expected: SchemaVerdict,
        /// The adapter's diagnostics, which carry Ajv's errors.
        stderr: String,
    },
    /// The schema did not compile (exit code 2), so no fixture was judged.
    Compilation {
        /// The adapter's diagnostics, which carry Ajv's compilation error.
        stderr: String,
    },
    /// The adapter could not complete validation: exit code 3 (an argument,
    /// file, or JSON failure), any other unlisted code, or a signal.
    Infrastructure {
        /// The adapter's exit code, absent when a signal ended it.
        code: Option<i32>,
        /// The adapter's diagnostics.
        stderr: String,
    },
    /// The adapter's report broke its contract.
    Report {
        /// What the contract required at the first disagreement.
        expected: String,
        /// What the adapter reported there.
        observed: String,
    },
}
