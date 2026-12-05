//! This module owns what a witness claims about the policy it was held to.

use std::collections::BTreeSet;

use super::policy_digest::PolicyDigest;
use super::witness_error::{WitnessError, WitnessField};
use super::witness_text;

/// The mechanism, rule version, governed modules and digest of one policy.
///
/// A claim comes from a policy, which computes the digest, or from a decoded
/// witness, which only carries it. No public constructor pairs a digest
/// with modules it was not computed over.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct PolicyClaim {
    mechanism: String,
    rule_version: u32,
    governed_modules: BTreeSet<String>,
    digest: PolicyDigest,
}

impl PolicyClaim {
    /// Admits the parts of a claim. Governed modules are validated by
    /// [`governed_module`] before they reach this constructor.
    pub(super) fn admit(
        mechanism: &str,
        rule_version: u32,
        governed_modules: BTreeSet<String>,
        digest: PolicyDigest,
    ) -> Result<Self, WitnessError> {
        if governed_modules.is_empty() {
            return Err(WitnessError::GovernedModulesEmpty);
        }
        Ok(Self {
            mechanism: witness_text::name(WitnessField::Mechanism, mechanism)?,
            rule_version,
            governed_modules,
            digest,
        })
    }

    /// The identifier of the mechanism that held the policy.
    #[must_use]
    pub fn mechanism(&self) -> &str {
        &self.mechanism
    }

    /// The version of the mechanism's rules.
    #[must_use]
    pub const fn rule_version(&self) -> u32 {
        self.rule_version
    }

    /// The top-level modules held to the law, in ascending byte order.
    #[must_use]
    pub const fn governed_modules(&self) -> &BTreeSet<String> {
        &self.governed_modules
    }

    /// The digest of the policy's canonical preimage.
    #[must_use]
    pub const fn digest(&self) -> &PolicyDigest {
        &self.digest
    }
}

/// Admits one governed module name: a bounded ASCII Rust identifier.
pub(super) fn governed_module(value: &str) -> Result<String, WitnessError> {
    witness_text::identifier(WitnessField::GovernedModules, value)
}
