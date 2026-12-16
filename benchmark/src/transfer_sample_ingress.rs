//! This module owns admission of a recorded `samples.tsv`: parsing the raw
//! text a run wrote back into validated samples, so a summary can be
//! recomputed from committed evidence.
//!
//! Admission is strict. The header must match exactly; every line needs
//! seven tab-separated fields; the order, operation and path must be known
//! names; the input length must be one the comparison runs; the numbers must
//! be canonical decimal (no sign, no leading zero); every line must carry the
//! same order; and no workload may repeat a pair index. Input beyond
//! `INPUT_BYTE_LIMIT` is refused rather than read. Line reading strips one
//! trailing `\r`, so a CRLF copy of a file admits the same samples.

use std::collections::BTreeSet;
use std::io::BufRead;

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
fn read_bounded(
    input: impl BufRead,
    limit: u64,
) -> Result<(TransferRunOrder, Vec<TransferSample>), TransferSampleError> {
    let mut lines = input
        .take(limit.checked_add(1).ok_or_else(|| too_large_error(limit))?)
        .lines();
    let header = next_line(&mut lines)?.ok_or_else(|| defect(1, TransferSampleDefect::Header))?;
    let mut consumed = within(0, &header, limit)?;
    if header != SAMPLE_HEADER {
        return Err(defect(1, TransferSampleDefect::Header));
    }
    let mut order = None;
    let mut samples = Vec::new();
    let mut seen = BTreeSet::new();
    let mut number = 1_usize;
    while let Some(line) = next_line(&mut lines)? {
        number = number
            .checked_add(1)
            .ok_or_else(|| too_large_error(limit))?;
        consumed = within(consumed, &line, limit)?;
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

/// Adds one line and its newline to `consumed`, refusing a total past
/// `limit` or one that overflows.
fn within(consumed: u64, line: &str, limit: u64) -> Result<u64, TransferSampleError> {
    u64::try_from(line.len())
        .ok()
        .and_then(|length| length.checked_add(1))
        .and_then(|length| consumed.checked_add(length))
        .filter(|total| *total <= limit)
        .ok_or_else(|| too_large_error(limit))
}

const fn too_large_error(limit: u64) -> TransferSampleError {
    TransferSampleError::InputTooLarge { limit }
}

fn admit(line: &str) -> Result<(TransferRunOrder, TransferSample), TransferSampleDefect> {
    let fields: Vec<&str> = line.split('\t').collect();
    let [order, length, operation, path, pair, elapsed, cpu] = fields.as_slice() else {
        return Err(TransferSampleDefect::FieldCount);
    };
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

fn next_line(
    lines: &mut impl Iterator<Item = std::io::Result<String>>,
) -> Result<Option<String>, TransferSampleError> {
    lines
        .next()
        .transpose()
        .map_err(|source| TransferSampleError::Input { source })
}

const fn defect(line: usize, kind: TransferSampleDefect) -> TransferSampleError {
    TransferSampleError::MalformedSamples { line, kind }
}

#[cfg(test)]
#[path = "transfer_sample_ingress_tests.rs"]
mod tests;
