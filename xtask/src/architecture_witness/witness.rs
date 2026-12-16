//! This module owns the admitted witness and its checked construction.

use std::collections::BTreeSet;

use super::WITNESS_MAXIMUM_BYTES;
use super::checked_commit::CheckedCommit;
use super::exception_entry::{self, ExceptionEntry};
use super::known_limitation::KnownLimitation;
#[cfg(feature = "repository-tasks")]
use super::policy::ArchitecturePolicy;
use super::policy_claim::PolicyClaim;
use super::violation::Violation;
use super::witness_encoding;
use super::witness_error::{WitnessError, WitnessField};
use super::witness_text;

/// What a mechanism found and what is known about its reach.
///
/// Each set orders its entries as the record's arrays do, so no caller can
/// supply an order and no map or filesystem order reaches the bytes.
#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct WitnessFindings {
    /// Adapter-owned names governed files name with no exception.
    pub violations: BTreeSet<Violation>,
    /// Register entries that admitted a name the check observed.
    pub exceptions_used: BTreeSet<ExceptionEntry>,
    /// Recorded programs the mechanism is known to judge wrongly.
    pub known_limitations: BTreeSet<KnownLimitation>,
}

/// One admitted `keep.architecture.witness` record, version `1.0.0`.
///
/// A witness exists only for a check that ran to a verdict. A check that
/// refused its input has no witness in this version.
///
/// A witness is built from a policy, which computes the digest, or decoded
/// from bytes, which only carry one. A decoded witness's policy claim cannot
/// be used to build another witness: the one public constructor takes the
/// policy itself.
#[derive(Clone, Debug, Eq, PartialEq)]
#[must_use]
pub struct ArchitectureWitness {
    checked_commit: CheckedCommit,
    checker_version: String,
    policy: PolicyClaim,
    findings: WitnessFindings,
}

impl ArchitectureWitness {
    /// Admits a witness of a check held to `policy`.
    ///
    /// Allocates the encoding once to measure it.
    ///
    /// # Errors
    ///
    /// Returns [`WitnessError::ExceptionNotInRegister`] when an exception
    /// used is not an entry of the policy's register, and every refusal of
    /// a decoded witness: [`WitnessError::Text`] for a checker version that
    /// is not bounded text, [`WitnessError::ExceptionScopeRepeated`] for two
    /// exceptions with one file and name, and
    /// [`WitnessError::EncodedTooLarge`] for an encoding over
    /// [`WITNESS_MAXIMUM_BYTES`].
    #[cfg(feature = "repository-tasks")]
    pub fn new(
        checked_commit: CheckedCommit,
        checker_version: &str,
        policy: &ArchitecturePolicy,
        findings: WitnessFindings,
    ) -> Result<Self, WitnessError> {
        let unregistered = findings
            .exceptions_used
            .iter()
            .find(|entry| !policy.exceptions().contains(*entry));
        if let Some(entry) = unregistered {
            return Err(WitnessError::ExceptionNotInRegister {
                file: entry.file().to_owned(),
                name: entry.name().to_owned(),
            });
        }
        Self::admit(
            checked_commit,
            checker_version,
            policy.claim().clone(),
            findings,
        )
    }

    /// Admits a witness whose policy claim is computed or decoded.
    pub(super) fn admit(
        checked_commit: CheckedCommit,
        checker_version: &str,
        policy: PolicyClaim,
        findings: WitnessFindings,
    ) -> Result<Self, WitnessError> {
        exception_entry::distinct_scopes(&findings.exceptions_used)?;
        let witness = Self {
            checked_commit,
            checker_version: witness_text::name(WitnessField::CheckerVersion, checker_version)?,
            policy,
            findings,
        };
        let observed = witness.to_canonical_json().len();
        if observed > WITNESS_MAXIMUM_BYTES {
            return Err(WitnessError::EncodedTooLarge {
                maximum: WITNESS_MAXIMUM_BYTES,
                observed,
            });
        }
        Ok(witness)
    }

    /// Writes the witness's one canonical encoding. Allocates the bytes.
    #[must_use]
    pub fn to_canonical_json(&self) -> Vec<u8> {
        witness_encoding::encode(self)
    }

    /// The commit the check ran against and whether the tree matched it.
    pub const fn checked_commit(&self) -> &CheckedCommit {
        &self.checked_commit
    }

    /// The version of the program that ran the check.
    #[must_use]
    pub fn checker_version(&self) -> &str {
        &self.checker_version
    }

    /// The mechanism, rule version, governed modules and policy digest.
    ///
    /// For a decoded witness the digest is a claim the decoder did not
    /// verify.
    pub const fn policy(&self) -> &PolicyClaim {
        &self.policy
    }

    /// The violations, the exceptions used and the known limitations.
    pub const fn findings(&self) -> &WitnessFindings {
        &self.findings
    }
}
