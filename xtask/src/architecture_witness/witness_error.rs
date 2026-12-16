//! This module owns the typed refusals of witness field validation.

use std::error::Error;
use std::fmt;

use crate::protocol_admission::RelativePathError;

/// The witness field a refusal names.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum WitnessField {
    /// `checked_commit.commit`.
    Commit,
    /// `checker_version`.
    CheckerVersion,
    /// `exceptions_used`.
    ExceptionsUsed,
    /// `exceptions_used[].file`.
    ExceptionFile,
    /// `exceptions_used[].name`.
    ExceptionName,
    /// `exceptions_used[].owner`.
    ExceptionOwner,
    /// `exceptions_used[].retirement_issue`.
    ExceptionRetirementIssue,
    /// `exceptions_used[].approving_adr`.
    ExceptionApprovingAdr,
    /// `governed_modules`.
    GovernedModules,
    /// `known_limitations`.
    KnownLimitations,
    /// `known_limitations[].corpus`.
    LimitationCorpus,
    /// `known_limitations[].fixture`.
    LimitationFixture,
    /// `mechanism`.
    Mechanism,
    /// `policy_digest`.
    PolicyDigest,
    /// The policy's adapter module name, which only the preimage carries.
    PolicyAdapterModule,
    /// The policy's crate root file, which only the preimage carries.
    PolicyCrateRootFile,
    /// The policy's source prefix, which only the preimage carries.
    PolicySourcePrefix,
    /// `violations`.
    Violations,
    /// `violations[].file`.
    ViolationFile,
    /// `violations[].name`.
    ViolationName,
}

/// Why a text value was refused.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum TextRefusal {
    /// The value is empty.
    Empty,
    /// The value is longer than the field admits.
    TooLong {
        /// The largest admitted length in bytes.
        maximum: usize,
        /// The observed length in bytes.
        observed: usize,
    },
    /// The value contains a control character: one of U+0000 to U+001F or
    /// U+007F to U+009F. The set is the format's own and is written out.
    ControlCharacter,
    /// The value is not an ASCII Rust identifier.
    NotIdentifier,
    /// The value is not lowercase hexadecimal.
    NotLowerHex,
    /// The value has a length no admitted digest or commit name has.
    HexLength {
        /// The observed length in characters.
        observed: usize,
    },
}

/// A refusal to construct a witness value.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum WitnessError {
    /// A text field broke its bound or alphabet.
    Text {
        /// The field refused.
        field: WitnessField,
        /// What was wrong with it.
        refusal: TextRefusal,
    },
    /// A path is outside `keep.golden-file-worldline.path/v1`.
    Path {
        /// The field refused.
        field: WitnessField,
        /// What was wrong with it.
        refusal: RelativePathError,
    },
    /// A witness must name at least one governed module.
    GovernedModulesEmpty,
    /// The canonical encoding would exceed the record's size bound.
    EncodedTooLarge {
        /// The largest admitted encoding in bytes.
        maximum: usize,
        /// The length the encoding would have.
        observed: usize,
    },
    /// Two entries cover one file and name.
    ExceptionScopeRepeated {
        /// The file both entries cover.
        file: String,
        /// The name both entries cover.
        name: String,
    },
    /// A witness says a check used an entry its policy's register lacks.
    ExceptionNotInRegister {
        /// The file the entry covers.
        file: String,
        /// The name the entry covers.
        name: String,
    },
}

impl fmt::Display for WitnessError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Text { field, refusal } => {
                write!(formatter, "witness field {field:?} is refused: {refusal:?}")
            }
            Self::Path { field, refusal } => {
                write!(formatter, "witness path {field:?} is refused: {refusal}")
            }
            Self::GovernedModulesEmpty => {
                formatter.write_str("a witness names at least one governed module")
            }
            Self::EncodedTooLarge { maximum, observed } => write!(
                formatter,
                "witness encoding of {observed} bytes exceeds {maximum} bytes"
            ),
            Self::ExceptionScopeRepeated { file, name } => write!(
                formatter,
                "two exception entries cover {name:?} in {file:?}"
            ),
            Self::ExceptionNotInRegister { file, name } => write!(
                formatter,
                "the exception for {name:?} in {file:?} is not in the policy's register"
            ),
        }
    }
}

impl Error for WitnessError {
    fn source(&self) -> Option<&(dyn Error + 'static)> {
        match self {
            Self::Path { refusal, .. } => Some(refusal),
            _ => None,
        }
    }
}
