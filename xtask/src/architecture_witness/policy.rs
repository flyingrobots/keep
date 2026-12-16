//! This module owns the architecture policy, its canonical preimage and its
//! digest.
//!
//! The policy is everything that decides the import-direction verdict other
//! than the source being checked. Its digest is BLAKE3 over a typed,
//! domain-separated, length-prefixed binary preimage. The preimage is laid
//! out field by field below and in the format page; the witness's JSON is
//! never hashed.

use std::collections::BTreeSet;

use super::exception_entry::{self, ExceptionEntry};
use super::policy_claim::{self, PolicyClaim};
use super::policy_digest::PolicyDigest;
use super::policy_error::PolicyError;
use super::witness_error::WitnessField;
use super::witness_text;

/// The preimage's first bytes: the domain and one zero byte.
pub(super) const POLICY_DOMAIN: &[u8] = b"keep.architecture.policy/v1\0";

/// The bounds that turn a pass into a refusal.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct ResolverBounds {
    /// The largest source the mechanism reads, in bytes.
    pub source_bytes: u64,
    /// The most module files the mechanism loads.
    pub module_loads: u64,
    /// The deepest chain of names the mechanism follows.
    pub resolution_depth: u64,
    /// The most name lookups the mechanism makes for one name.
    pub resolution_lookups: u64,
    /// The most path segments one `use` tree may expand to.
    pub expanded_segments: u64,
    /// The deepest nesting of brace groups one `use` tree may have.
    pub use_group_depth: u64,
    /// The deepest nesting of inline `mod` blocks one source file may have.
    pub inline_module_depth: u64,
}

/// The inputs of a policy, before validation.
#[derive(Clone, Debug)]
pub struct PolicyParts<'parts> {
    /// The identifier of the mechanism that holds the policy.
    pub mechanism: &'parts str,
    /// The version of the mechanism's rules.
    pub rule_version: u32,
    /// The directory prefix of the sources the law reads.
    pub source_prefix: &'parts str,
    /// The file whose `mod` declarations root the module tree the law reads.
    pub crate_root_file: &'parts str,
    /// The top-level module whose items no governed module may name.
    pub adapter_module: &'parts str,
    /// The top-level modules held to the law, in any order.
    pub governed_modules: &'parts [&'parts str],
    /// The exception register, entry by entry.
    pub exceptions: BTreeSet<ExceptionEntry>,
    /// The most entries the register may hold.
    pub exception_ceiling: u32,
    /// The bounds that turn a pass into a refusal.
    pub bounds: ResolverBounds,
}

/// One validated policy with its canonical preimage.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ArchitecturePolicy {
    claim: PolicyClaim,
    exceptions: BTreeSet<ExceptionEntry>,
    preimage: Vec<u8>,
}

impl ArchitecturePolicy {
    /// Validates the inputs, builds the preimage and computes the digest.
    ///
    /// # Errors
    ///
    /// Returns [`PolicyError`] when a text input is refused, no module or a
    /// repeated module is governed, or the register exceeds its ceiling.
    pub fn new(parts: PolicyParts<'_>) -> Result<Self, PolicyError> {
        let governed = governed_modules(parts.governed_modules)?;
        if u32::try_from(parts.exceptions.len()).map_or(true, |held| held > parts.exception_ceiling)
        {
            return Err(PolicyError::ExceptionCeilingExceeded {
                ceiling: parts.exception_ceiling,
                observed: parts.exceptions.len(),
            });
        }
        exception_entry::distinct_scopes(&parts.exceptions)?;
        let source_prefix =
            witness_text::name(WitnessField::PolicySourcePrefix, parts.source_prefix)?;
        let crate_root_file =
            witness_text::source_path(WitnessField::PolicyCrateRootFile, parts.crate_root_file)?;
        let adapter_module =
            witness_text::identifier(WitnessField::PolicyAdapterModule, parts.adapter_module)?;
        let mechanism = witness_text::name(WitnessField::Mechanism, parts.mechanism)?;
        let mut preimage = Preimage(POLICY_DOMAIN.to_vec());
        preimage.text(&mechanism)?;
        preimage.unsigned_32(parts.rule_version);
        preimage.text(&source_prefix)?;
        preimage.text(&crate_root_file)?;
        preimage.text(&adapter_module)?;
        preimage.count(governed.len())?;
        for module in &governed {
            preimage.text(module)?;
        }
        preimage.unsigned_32(parts.exception_ceiling);
        preimage.register(&parts.exceptions)?;
        preimage.bounds(parts.bounds);
        let digest = PolicyDigest::from_bytes(*blake3::hash(&preimage.0).as_bytes());
        Ok(Self {
            claim: PolicyClaim::admit(&mechanism, parts.rule_version, governed, digest)?,
            exceptions: parts.exceptions,
            preimage: preimage.0,
        })
    }

    /// The bytes the digest is computed over.
    #[must_use]
    pub fn preimage(&self) -> &[u8] {
        &self.preimage
    }

    /// The BLAKE3 digest of the preimage.
    #[must_use]
    pub const fn digest(&self) -> &PolicyDigest {
        self.claim.digest()
    }

    /// What a witness held to this policy claims about it.
    #[must_use]
    pub const fn claim(&self) -> &PolicyClaim {
        &self.claim
    }

    /// The exception register, in ascending order.
    #[must_use]
    pub const fn exceptions(&self) -> &BTreeSet<ExceptionEntry> {
        &self.exceptions
    }
}

fn governed_modules(modules: &[&str]) -> Result<BTreeSet<String>, PolicyError> {
    let mut governed = BTreeSet::new();
    for module in modules {
        let admitted = policy_claim::governed_module(module)?;
        if !governed.insert(admitted) {
            return Err(PolicyError::GovernedModuleRepeated {
                module: (*module).to_owned(),
            });
        }
    }
    Ok(governed)
}

/// The preimage under construction. Every integer is big-endian.
struct Preimage(Vec<u8>);

impl Preimage {
    fn unsigned_32(&mut self, value: u32) {
        self.0.extend_from_slice(&value.to_be_bytes());
    }

    /// Writes a count or length as a 32-bit prefix.
    fn count(&mut self, observed: usize) -> Result<(), PolicyError> {
        let prefix =
            u32::try_from(observed).map_err(|_| PolicyError::PreimageLength { observed })?;
        self.unsigned_32(prefix);
        Ok(())
    }

    /// Writes text as its length in bytes, then its UTF-8 bytes.
    fn text(&mut self, text: &str) -> Result<(), PolicyError> {
        self.count(text.len())?;
        self.0.extend_from_slice(text.as_bytes());
        Ok(())
    }

    /// Writes the register: a count, then each entry's five fields, in the
    /// set's ascending order.
    fn register(&mut self, entries: &BTreeSet<ExceptionEntry>) -> Result<(), PolicyError> {
        self.count(entries.len())?;
        for entry in entries {
            self.text(entry.file())?;
            self.text(entry.name())?;
            self.text(entry.owner())?;
            self.text(entry.retirement_issue())?;
            self.text(entry.approving_adr())?;
        }
        Ok(())
    }

    fn bounds(&mut self, bounds: ResolverBounds) {
        let ResolverBounds {
            source_bytes,
            module_loads,
            resolution_depth,
            resolution_lookups,
            expanded_segments,
            use_group_depth,
            inline_module_depth,
        } = bounds;
        for bound in [
            source_bytes,
            module_loads,
            resolution_depth,
            resolution_lookups,
            expanded_segments,
            use_group_depth,
            inline_module_depth,
        ] {
            self.0.extend_from_slice(&bound.to_be_bytes());
        }
    }
}
