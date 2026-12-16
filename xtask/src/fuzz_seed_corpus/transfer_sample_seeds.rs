//! This module owns the transfer-sample admission seeds: a committed run and
//! the CRLF byte-bound regressions, each behind its four-byte bound prefix.

use super::{FuzzSeedError, Seed};

const COMMITTED_RUN: &[u8] =
    include_bytes!("../../../docs/audits/pr-landing-evidence/316/run-1/samples.tsv");
const CRLF_ROWS: &[u8] =
    b"order\tinput_bytes\toperation\tpath\tpair\telapsed_ns\tprocess_cpu_ns\r\n\
pipeline-first\t1048576\tread-to-write\tpipeline\t0\t100\t90\r\n\
pipeline-first\t1048576\tread-to-write\tpipeline\t1\t100\t90\r\n";

pub(super) fn seeds() -> Result<Vec<Seed>, FuzzSeedError> {
    let exact = bound(CRLF_ROWS.len())?;
    Ok(vec![
        Seed::new(
            "transfer_samples",
            "committed-run",
            bounded(u32::MAX, COMMITTED_RUN),
        )?,
        Seed::new(
            "transfer_samples",
            "crlf-exact-bound",
            bounded(exact, CRLF_ROWS),
        )?,
        Seed::new(
            "transfer_samples",
            "crlf-cut-by-bound",
            bounded(exact.saturating_sub(4), CRLF_ROWS),
        )?,
    ])
}

fn bound(length: usize) -> Result<u32, FuzzSeedError> {
    u32::try_from(length).map_err(|_| {
        FuzzSeedError::violation("transfer_samples seed exceeds a u32 bound".to_owned())
    })
}

fn bounded(limit: u32, input: &[u8]) -> Vec<u8> {
    [limit.to_le_bytes().as_slice(), input].concat()
}
