//! This module owns admission of a recorded `samples.tsv`: parsing the raw
//! text a run wrote back into validated samples, so a summary can be
//! recomputed from committed evidence.
//!
//! Admission is strict. The header must match exactly; every line needs
//! seven tab-separated fields; the order, operation and path must be known
//! names; the input length must be one the comparison runs; the numbers must
//! be canonical decimal (no sign, no leading zero); every line must carry the
//! same order; and no workload may repeat a pair index. Input beyond
//! `INPUT_BYTE_LIMIT` raw bytes, line ends included, is refused rather than
//! read. Line reading strips `\n` or `\r\n`, so a CRLF copy of a file admits
//! the same samples, though it is charged one more byte per line.

use std::collections::BTreeSet;
use std::io::{BufRead, Take};

use crate::transfer_sample::{INPUT_LENGTHS, TransferSample};
use crate::{
    TransferOperation, TransferPath, TransferRunOrder, TransferSampleDefect, TransferSampleError,
};

/// The raw sample file's header line.
pub(super) const SAMPLE_HEADER: &str =
    "order\tinput_bytes\toperation\tpath\tpair\telapsed_ns\tprocess_cpu_ns";
/// The most bytes one sample file may hold.
const INPUT_BYTE_LIMIT: u64 = 64 * 1024 * 1024;

type Key = (usize, &'static str, &'static str, usize);

/// Reads one run's raw samples and the order they were taken under.
pub(super) fn read(
    input: impl BufRead,
) -> Result<(TransferRunOrder, Vec<TransferSample>), TransferSampleError> {
    read_bounded(input, INPUT_BYTE_LIMIT)
}

/// As [`read`], refusing input beyond `limit` bytes.
pub(super) fn read_bounded(
    input: impl BufRead,
    limit: u64,
) -> Result<(TransferRunOrder, Vec<TransferSample>), TransferSampleError> {
    let mut lines = BoundedLines::new(input, limit)?;
    let header = lines
        .next_line()?
        .ok_or_else(|| defect(1, TransferSampleDefect::Header))?;
    if header != SAMPLE_HEADER {
        return Err(defect(1, TransferSampleDefect::Header));
    }
    let mut order = None;
    let mut samples = Vec::new();
    let mut seen = BTreeSet::new();
    let mut number = 1_usize;
    while let Some(line) = lines.next_line()? {
        number = number
            .checked_add(1)
            .ok_or_else(|| too_large_error(limit))?;
        let (line_order, sample) = admit(&line).map_err(|kind| defect(number, kind))?;
        if *order.get_or_insert(line_order) != line_order {
            return Err(defect(number, TransferSampleDefect::MixedOrder));
        }
        if !seen.insert(key(&sample)) {
            return Err(defect(number, TransferSampleDefect::DuplicatePair));
        }
        samples.push(sample);
    }
    let order = order.ok_or_else(|| defect(number, TransferSampleDefect::Empty))?;
    Ok((order, samples))
}

/// Lines of at most `limit` raw bytes in total, terminators included.
///
/// The count is taken before the line end is stripped, so a CRLF file is
/// charged both bytes of each terminator. The reader yields at most
/// `limit + 1` bytes; reaching that byte refuses the input rather than
/// mistaking the cut for the end of the file.
struct BoundedLines<R> {
    input: Take<R>,
    consumed: u64,
    limit: u64,
}

impl<R: BufRead> BoundedLines<R> {
    fn new(input: R, limit: u64) -> Result<Self, TransferSampleError> {
        let readable = limit.checked_add(1).ok_or_else(|| too_large_error(limit))?;
        Ok(Self {
            input: input.take(readable),
            consumed: 0,
            limit,
        })
    }

    /// The next line without its `\n` or `\r\n`, or `None` at the end.
    fn next_line(&mut self) -> Result<Option<String>, TransferSampleError> {
        let mut raw = Vec::new();
        let read = self
            .input
            .read_until(b'\n', &mut raw)
            .map_err(|source| TransferSampleError::Input { source })?;
        if read == 0 {
            return Ok(None);
        }
        self.consumed = u64::try_from(read)
            .ok()
            .and_then(|length| self.consumed.checked_add(length))
            .filter(|total| *total <= self.limit)
            .ok_or_else(|| too_large_error(self.limit))?;
        if raw.last() == Some(&b'\n') {
            raw.pop();
            if raw.last() == Some(&b'\r') {
                raw.pop();
            }
        }
        String::from_utf8(raw)
            .map(Some)
            .map_err(|source| TransferSampleError::Input {
                source: std::io::Error::new(std::io::ErrorKind::InvalidData, source),
            })
    }
}

const fn too_large_error(limit: u64) -> TransferSampleError {
    TransferSampleError::InputTooLarge { limit }
}

fn admit(line: &str) -> Result<(TransferRunOrder, TransferSample), TransferSampleDefect> {
    // Seven fixed slots, then a check for an eighth: memory does not grow
    // with the number of tabs on a malformed line.
    let mut split = line.split('\t');
    let mut fields = [""; 7];
    for slot in &mut fields {
        *slot = split.next().ok_or(TransferSampleDefect::FieldCount)?;
    }
    if split.next().is_some() {
        return Err(TransferSampleDefect::FieldCount);
    }
    let [order, length, operation, path, pair, elapsed, cpu] = fields;
    let order = TransferRunOrder::parse(order).ok_or(TransferSampleDefect::Order)?;
    let length = decimal(length)
        .and_then(|value| usize::try_from(value).ok())
        .filter(|value| INPUT_LENGTHS.contains(value))
        .ok_or(TransferSampleDefect::InputLength)?;
    let sample = TransferSample {
        length,
        operation: TransferOperation::parse(operation).ok_or(TransferSampleDefect::Operation)?,
        path: TransferPath::parse(path).ok_or(TransferSampleDefect::Path)?,
        pair: decimal(pair)
            .and_then(|value| usize::try_from(value).ok())
            .ok_or(TransferSampleDefect::Number)?,
        elapsed_ns: decimal(elapsed).ok_or(TransferSampleDefect::Number)?,
        process_cpu_ns: decimal(cpu).ok_or(TransferSampleDefect::Number)?,
    };
    Ok((order, sample))
}

/// Canonical unsigned decimal: digits only, no leading zero unless zero.
fn decimal(text: &str) -> Option<u128> {
    let canonical = !text.is_empty()
        && text.bytes().all(|byte| byte.is_ascii_digit())
        && (text == "0" || !text.starts_with('0'));
    canonical.then(|| text.parse().ok()).flatten()
}

const fn key(sample: &TransferSample) -> Key {
    (
        sample.length,
        sample.operation.name(),
        sample.path.name(),
        sample.pair,
    )
}

const fn defect(line: usize, kind: TransferSampleDefect) -> TransferSampleError {
    TransferSampleError::MalformedSamples { line, kind }
}

#[cfg(test)]
#[path = "transfer_sample_ingress_tests.rs"]
mod tests;
