//! This module owns admission of a declared test set against an executable.

use std::collections::BTreeSet;

use super::error::ResourceProfileError;
use super::profile_limits::ResourceClass;

/// One test named for profiled execution with its declared size class.
pub(crate) struct DeclaredTest {
    class: ResourceClass,
    name: String,
}

impl DeclaredTest {
    /// Declares one exact libtest name in one size class.
    pub(crate) const fn new(name: String, class: ResourceClass) -> Self {
        Self { class, name }
    }

    /// Returns the declared size class.
    pub(crate) const fn class(&self) -> ResourceClass {
        self.class
    }

    /// Returns the exact libtest name.
    pub(crate) fn name(&self) -> &str {
        &self.name
    }
}

/// A non-empty set of declared tests in which every name appears once.
pub(crate) struct DeclaredSet {
    declaration: &'static str,
    tests: Vec<DeclaredTest>,
}

impl DeclaredSet {
    /// Admits the declarations in the given order.
    ///
    /// `declaration` is the repository-relative source file that holds the
    /// set; a drift refusal names it as the place to edit.
    ///
    /// # Errors
    ///
    /// Refuses an empty set, which would report success without running
    /// anything, and a name declared twice, which would have two classes.
    pub(crate) fn new(
        declaration: &'static str,
        tests: Vec<DeclaredTest>,
    ) -> Result<Self, ResourceProfileError> {
        if tests.is_empty() {
            return Err(ResourceProfileError::EmptyDeclaredSet);
        }
        let mut names = BTreeSet::new();
        for test in &tests {
            if !names.insert(test.name()) {
                return Err(ResourceProfileError::DuplicateDeclaration {
                    test: test.name().to_owned(),
                });
            }
        }
        Ok(Self { declaration, tests })
    }

    /// Returns the declarations in declared order.
    pub(crate) fn tests(&self) -> &[DeclaredTest] {
        &self.tests
    }

    /// Requires the executable to list exactly the declared tests in a scope.
    ///
    /// `listed` holds every test the executable contains. A listed test whose
    /// name starts with `scope` must be declared, and every declared test
    /// must be listed; tests outside the scope are not this set's concern.
    ///
    /// # Errors
    ///
    /// Returns every undeclared and every absent name, each in sorted order.
    pub(crate) fn reconcile(
        &self,
        listed: &[String],
        scope: &str,
    ) -> Result<(), ResourceProfileError> {
        let declared = self
            .tests
            .iter()
            .map(DeclaredTest::name)
            .collect::<BTreeSet<_>>();
        let listed = listed.iter().map(String::as_str).collect::<BTreeSet<_>>();
        let undeclared = listed
            .iter()
            .filter(|name| name.starts_with(scope) && !declared.contains(*name))
            .map(|name| (*name).to_owned())
            .collect::<Vec<_>>();
        let missing = declared
            .difference(&listed)
            .map(|name| (*name).to_owned())
            .collect::<Vec<_>>();
        if undeclared.is_empty() && missing.is_empty() {
            Ok(())
        } else {
            Err(ResourceProfileError::DeclaredSetDrift {
                declaration: self.declaration,
                missing,
                undeclared,
            })
        }
    }
}

#[cfg(test)]
#[path = "declared_set_tests.rs"]
mod tests;
