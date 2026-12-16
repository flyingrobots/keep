//! This module owns one known enforcement limitation of a mechanism.

use super::witness_error::{WitnessError, WitnessField};
use super::witness_text;

/// How a mechanism gets a recorded program wrong.
///
/// The words are the architecture zoo's, so a limitation reads the same in
/// the corpus and in a witness.
#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub enum LimitationKind {
    /// The program violates the law and the mechanism passes it in silence.
    CannotEnforce,
    /// The program is lawful and the mechanism reports a violation.
    FalselyReports,
}

impl LimitationKind {
    /// The words of the `kind` member, in ascending byte order.
    pub(super) const WORDS: [(Self, &'static str); 2] = [
        (Self::CannotEnforce, "cannot-enforce"),
        (Self::FalselyReports, "falsely-reports"),
    ];

    /// The word the `kind` member carries.
    #[must_use]
    pub const fn word(self) -> &'static str {
        match self {
            Self::CannotEnforce => "cannot-enforce",
            Self::FalselyReports => "falsely-reports",
        }
    }
}

/// A recorded program the mechanism is known to judge wrongly.
///
/// Limitations order by corpus, then fixture, then kind, as UTF-8 bytes.
/// That is the order of the `known_limitations` array.
#[derive(Clone, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub struct KnownLimitation {
    corpus: String,
    fixture: String,
    kind: LimitationKind,
}

impl KnownLimitation {
    /// Admits the corpus coordinate, the fixture name and the kind.
    ///
    /// # Errors
    ///
    /// Returns [`WitnessError::Text`] when the corpus or fixture is not
    /// bounded text.
    pub fn new(corpus: &str, fixture: &str, kind: LimitationKind) -> Result<Self, WitnessError> {
        Ok(Self {
            corpus: witness_text::name(WitnessField::LimitationCorpus, corpus)?,
            fixture: witness_text::name(WitnessField::LimitationFixture, fixture)?,
            kind,
        })
    }

    /// The coordinate of the corpus that records the program.
    #[must_use]
    pub fn corpus(&self) -> &str {
        &self.corpus
    }

    /// The fixture's name within the corpus.
    #[must_use]
    pub fn fixture(&self) -> &str {
        &self.fixture
    }

    /// How the mechanism gets the fixture wrong.
    #[must_use]
    pub const fn kind(&self) -> LimitationKind {
        self.kind
    }
}
