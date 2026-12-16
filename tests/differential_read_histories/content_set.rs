//! This module owns the generated logical contents both adapters are
//! populated with, and the contents deliberately left out of both.
//!
//! Every length and byte comes from the seeded stream. The classes are fixed
//! so that no seed can produce a set without an empty blob, a one-chunk blob
//! and a multi-chunk blob; a seed whose multi-chunk draw chunks into fewer
//! than two chunks is refused instead of silently weakening the class.
//!
//! Bounds: at most [`MAXIMUM_CONTENT_BYTES`] per content, five stored and
//! four absent contents, so one set holds under 2 MiB.

use std::error::Error;

use keep::FastCdc;

use super::seeded_stream::SeededStream;

/// The largest generated content, in bytes.
pub(super) const MAXIMUM_CONTENT_BYTES: usize = 256 * 1024;
/// The smallest multi-chunk draw; three average chunks of the registered profile.
const MULTI_CHUNK_MINIMUM_BYTES: u64 = 192 * 1024;
/// The largest one-chunk draw; below the registered profile's minimum chunk.
const ONE_CHUNK_MAXIMUM_BYTES: u64 = 8 * 1024;
/// How far past its first chunk the shared-prefix content may run.
const SHARED_PREFIX_TAIL_BYTES: u64 = 1024;

/// One generated content and where the registered profile cuts it.
#[derive(Clone, Debug, Eq, PartialEq)]
pub(super) struct GeneratedContent {
    name: &'static str,
    bytes: Vec<u8>,
    chunk_ends: Vec<u64>,
}

impl GeneratedContent {
    fn new(name: &'static str, bytes: Vec<u8>) -> Result<Self, Box<dyn Error>> {
        if bytes.len() > MAXIMUM_CONTENT_BYTES {
            return Err(format!("generated content `{name}` exceeds the content bound").into());
        }
        let mut chunk_ends = Vec::new();
        let mut detector = FastCdc::new();
        detector.feed(&bytes, |span| chunk_ends.push(span.end().get()))?;
        if let Some(span) = detector.finish()? {
            chunk_ends.push(span.end().get());
        }
        Ok(Self {
            name,
            bytes,
            chunk_ends,
        })
    }

    /// The class name used in reports.
    pub(super) const fn name(&self) -> &'static str {
        self.name
    }

    /// The exact logical bytes.
    pub(super) fn bytes(&self) -> &[u8] {
        &self.bytes
    }

    /// The exact logical length.
    pub(super) fn length(&self) -> Result<u64, Box<dyn Error>> {
        Ok(u64::try_from(self.bytes.len())?)
    }

    /// The exclusive end of every chunk but the last: the interior boundaries.
    pub(super) fn interior_boundaries(&self) -> &[u64] {
        self.chunk_ends
            .split_last()
            .map_or(&[], |(_, interior)| interior)
    }
}

/// The contents of one seed: those both adapters hold, and those neither does.
#[derive(Clone, Debug, Eq, PartialEq)]
pub(super) struct ContentSet {
    stored: Vec<GeneratedContent>,
    absent: Vec<GeneratedContent>,
}

impl ContentSet {
    /// Generates the content set `seed` names.
    ///
    /// # Errors
    ///
    /// Returns the chunker's refusal, or a generation error when the seed
    /// does not realize the multi-chunk class.
    pub(super) fn generate(seed: u64) -> Result<Self, Box<dyn Error>> {
        let mut stream = SeededStream::new(seed);
        let one_byte = stream.bytes(1);
        let one_chunk = drawn(&mut stream, 2, ONE_CHUNK_MAXIMUM_BYTES)?;
        let multi_chunk = drawn(
            &mut stream,
            MULTI_CHUNK_MINIMUM_BYTES,
            u64::try_from(MAXIMUM_CONTENT_BYTES)?,
        )?;
        let multi = GeneratedContent::new("multi-chunk", multi_chunk)?;
        let first_boundary = *multi
            .interior_boundaries()
            .first()
            .ok_or("the seed's multi-chunk draw has fewer than two chunks")?;
        let shared_end = first_boundary
            .saturating_add(stream.below(SHARED_PREFIX_TAIL_BYTES))
            .min(multi.length()?.saturating_sub(1));
        let shared_prefix = prefix(multi.bytes(), shared_end)?;
        let absent = absent_contents(&mut stream, &one_byte, &multi)?;
        Ok(Self {
            stored: vec![
                GeneratedContent::new("empty", Vec::new())?,
                GeneratedContent::new("one-byte", one_byte)?,
                GeneratedContent::new("one-chunk", one_chunk)?,
                multi,
                GeneratedContent::new("shared-prefix", shared_prefix)?,
            ],
            absent,
        })
    }

    /// The contents both adapters are populated with, in population order.
    pub(super) fn stored(&self) -> &[GeneratedContent] {
        &self.stored
    }

    /// Real contents neither adapter holds; their identities are well formed.
    pub(super) fn absent(&self) -> &[GeneratedContent] {
        &self.absent
    }
}

/// Contents left out of both adapters, each close to a stored one.
fn absent_contents(
    stream: &mut SeededStream,
    one_byte: &[u8],
    multi: &GeneratedContent,
) -> Result<Vec<GeneratedContent>, Box<dyn Error>> {
    let other_byte = one_byte.iter().map(|byte| !byte).collect();
    // Shares every chunk but the last with the stored multi-chunk content.
    let mut sibling = multi.bytes().to_vec();
    if let Some(last) = sibling.last_mut() {
        *last = !*last;
    }
    // Ends inside the stored content's first chunk, so it shares no chunk.
    let truncated_end = multi
        .interior_boundaries()
        .first()
        .map_or(0, |boundary| stream.between(1, boundary.saturating_sub(1)));
    Ok(vec![
        GeneratedContent::new("absent-one-byte", other_byte)?,
        GeneratedContent::new(
            "absent-one-chunk",
            drawn(stream, 2, ONE_CHUNK_MAXIMUM_BYTES)?,
        )?,
        GeneratedContent::new("absent-sibling", sibling)?,
        GeneratedContent::new("absent-truncation", prefix(multi.bytes(), truncated_end)?)?,
    ])
}

fn drawn(stream: &mut SeededStream, low: u64, high: u64) -> Result<Vec<u8>, Box<dyn Error>> {
    let length = usize::try_from(stream.between(low, high))?;
    Ok(stream.bytes(length))
}

fn prefix(bytes: &[u8], end: u64) -> Result<Vec<u8>, Box<dyn Error>> {
    Ok(bytes
        .get(..usize::try_from(end)?)
        .ok_or("prefix end lies outside its source")?
        .to_vec())
}
