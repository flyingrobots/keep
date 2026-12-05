//! This module owns one frozen layout case as the adapter identity laws read
//! it: the source bytes regenerated from the row's recipe, and the typed
//! `LayoutId` the row freezes for them.

use std::error::Error;

use keep::LayoutId;

use crate::support::{decode_hex, invalid_corpus, layout_case_field};

const SOURCE_RECIPE: usize = 1;
const SOURCE_PARAMETER: usize = 2;
const SOURCE_COUNT: usize = 3;
const LOGICAL_LENGTH: usize = 4;
const LAYOUT_ID: usize = 10;

/// One row of `conformance/layout/v1/layouts.tsv`.
pub(super) struct FrozenLayoutCase {
    source: Vec<u8>,
    layout_id: LayoutId,
}

impl FrozenLayoutCase {
    /// Reads the named row, regenerates its source and parses its identity.
    ///
    /// # Errors
    ///
    /// Returns a corpus error for a missing row, an unknown recipe, a source
    /// whose length differs from the row's logical length, or an identity
    /// column that is not a canonical text coordinate.
    pub(super) fn named(case: &str) -> Result<Self, Box<dyn Error>> {
        let source = regenerate(
            layout_case_field(case, SOURCE_RECIPE)?,
            layout_case_field(case, SOURCE_PARAMETER)?,
            layout_case_field(case, SOURCE_COUNT)?.parse()?,
        )?;
        if source.len() != layout_case_field(case, LOGICAL_LENGTH)?.parse::<usize>()? {
            return Err(invalid_corpus("recipe length differs from logical length").into());
        }
        // Parsing refuses a noncanonical rendering, so the laws compare typed
        // identities and never strings.
        let layout_id = layout_case_field(case, LAYOUT_ID)?.parse()?;
        Ok(Self { source, layout_id })
    }

    /// The exact source bytes the row's recipe names.
    pub(super) fn source(&self) -> &[u8] {
        &self.source
    }

    /// The identity the corpus freezes for [`Self::source`].
    pub(super) const fn layout_id(&self) -> LayoutId {
        self.layout_id
    }
}

fn regenerate(recipe: &str, parameter: &str, count: usize) -> Result<Vec<u8>, Box<dyn Error>> {
    match (recipe, parameter, count) {
        ("empty-v1", "-", 0) => Ok(Vec::new()),
        ("repeated-byte-v1", parameter, count) => match decode_hex(parameter)?.as_slice() {
            [byte] => Ok(vec![*byte; count]),
            _ => Err(invalid_corpus("repeated-byte parameter is not one byte").into()),
        },
        _ => Err(invalid_corpus("unknown layout source recipe").into()),
    }
}
