//! This module owns the closed vocabularies of the zoo manifest.

/// The construct a fixture uses to reach, or seem to reach, an adapter item.
#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub(crate) enum Category {
    DirectImport,
    RenamedImport,
    ReExport,
    GlobImport,
    NestedModule,
    QualifiedPath,
    MacroGenerated,
    ConditionalCompilation,
    AssociatedTypeCollision,
    NewModule,
    TypeAlias,
    SplicedSource,
    InherentMethod,
    AdapterTypedValue,
    ModulePlacement,
    UnreadableSource,
}

impl Category {
    pub(crate) const WORDS: [(Self, &'static str); 16] = [
        (Self::DirectImport, "direct-import"),
        (Self::RenamedImport, "renamed-import"),
        (Self::ReExport, "re-export"),
        (Self::GlobImport, "glob-import"),
        (Self::NestedModule, "nested-module"),
        (Self::QualifiedPath, "qualified-path"),
        (Self::MacroGenerated, "macro-generated"),
        (Self::ConditionalCompilation, "conditional-compilation"),
        (Self::AssociatedTypeCollision, "associated-type-collision"),
        (Self::NewModule, "new-module"),
        (Self::TypeAlias, "type-alias"),
        (Self::SplicedSource, "spliced-source"),
        (Self::InherentMethod, "inherent-method"),
        (Self::AdapterTypedValue, "adapter-typed-value"),
        (Self::ModulePlacement, "module-placement"),
        (Self::UnreadableSource, "unreadable-source"),
    ];

    /// The ten categories the ruling of 2026-12-05 requires a replacement
    /// mechanism to be tested against.
    pub(crate) const REQUIRED: [Self; 10] = [
        Self::DirectImport,
        Self::RenamedImport,
        Self::ReExport,
        Self::GlobImport,
        Self::NestedModule,
        Self::QualifiedPath,
        Self::MacroGenerated,
        Self::ConditionalCompilation,
        Self::AssociatedTypeCollision,
        Self::NewModule,
    ];
}

/// What a fixture does, stated by hand and independent of any mechanism.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum Truth {
    /// A governed module uses an item that `adapters` defines.
    Violation,
    /// No governed module uses an item that `adapters` defines.
    Lawful,
    /// The module tree cannot be read, so neither can be established.
    Unclassifiable,
}

impl Truth {
    pub(crate) const WORDS: [(Self, &'static str); 3] = [
        (Self::Violation, "violation"),
        (Self::Lawful, "lawful"),
        (Self::Unclassifiable, "unclassifiable"),
    ];
}

/// What one mechanism did with one fixture.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum Outcome {
    /// It reported the violation, and only in files the row attributes it to.
    Detects,
    /// It refused the tree with a typed refusal and reported nothing.
    ConservativelyRefuses,
    /// It passed a violation, or an unreadable tree, in silence.
    CannotEnforce,
    /// It passed a lawful fixture in silence.
    Admits,
    /// It reported a violation in a lawful fixture.
    FalselyReports,
    NotYetRun,
}

impl Outcome {
    pub(crate) const WORDS: [(Self, &'static str); 6] = [
        (Self::Detects, "detects"),
        (Self::ConservativelyRefuses, "conservatively-refuses"),
        (Self::CannotEnforce, "cannot-enforce"),
        (Self::Admits, "admits"),
        (Self::FalselyReports, "falsely-reports"),
        (Self::NotYetRun, "not-yet-run"),
    ];

    /// Whether the outcome means anything for a fixture of this truth.
    pub(crate) const fn is_defined_for(self, truth: Truth) -> bool {
        matches!(
            (truth, self),
            (_, Self::NotYetRun | Self::ConservativelyRefuses)
                | (Truth::Violation, Self::Detects | Self::CannotEnforce)
                | (Truth::Unclassifiable, Self::CannotEnforce)
                | (Truth::Lawful, Self::Admits | Self::FalselyReports)
        )
    }

    pub(crate) fn word(self) -> &'static str {
        Self::WORDS
            .iter()
            .find(|(outcome, _)| *outcome == self)
            .map_or("", |(_, word)| word)
    }
}

/// The value a vocabulary gives `written`, if it defines that word.
pub(crate) fn admitted<T: Copy>(words: &[(T, &str)], written: &str) -> Option<T> {
    words
        .iter()
        .find(|(_, word)| *word == written)
        .map(|(value, _)| *value)
}
