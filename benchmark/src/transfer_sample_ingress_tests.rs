//! Laws for admitting recorded sample files, and the reproduction law that
//! recomputes the committed #72 summary from the committed raw samples.

use std::error::Error;
use std::fs::{self, File};
use std::io::BufReader;
use std::path::PathBuf;

use super::{read, read_bounded};
use crate::{TransferSampleDefect, TransferSampleError, TransferSampleRecord};

const HEADER: &str = "order\tinput_bytes\toperation\tpath\tpair\telapsed_ns\tprocess_cpu_ns\n";
const LINE: &str = "pipeline-first\t1048576\tread-to-write\tpipeline\t0\t100\t90\n";

fn evidence() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../docs/audits/pr-landing-evidence/316")
}

fn refusal(text: &str) -> Option<(usize, TransferSampleDefect)> {
    match read(text.as_bytes()) {
        Err(TransferSampleError::MalformedSamples { line, kind }) => Some((line, kind)),
        _ => None,
    }
}

#[test]
fn the_committed_summary_is_recomputed_byte_for_byte_from_the_committed_samples()
-> Result<(), Box<dyn Error>> {
    let mut runs = Vec::new();
    for run in 1..=5 {
        let path = evidence().join(format!("run-{run}/samples.tsv"));
        runs.push(TransferSampleRecord::read_samples(BufReader::new(
            File::open(path)?,
        ))?);
    }
    let mut recomputed = Vec::new();

    TransferSampleRecord::write_summary_table(&runs, &mut recomputed)?;

    let committed = fs::read(evidence().join("summary-all.tsv"))?;
    assert!(
        recomputed == committed,
        "recomputed summary differs from summary-all.tsv"
    );
    Ok(())
}

#[test]
fn a_valid_record_is_admitted_with_its_order() -> Result<(), TransferSampleError> {
    let (order, samples) = read(format!("{HEADER}{LINE}").as_bytes())?;

    assert_eq!(order.name(), "pipeline-first");
    assert_eq!(samples.len(), 1);
    Ok(())
}

#[test]
fn a_wrong_or_missing_header_is_refused_on_line_one() {
    assert_eq!(refusal(""), Some((1, TransferSampleDefect::Header)));
    assert_eq!(refusal(LINE), Some((1, TransferSampleDefect::Header)));
}

#[test]
fn a_header_without_samples_is_refused() {
    assert_eq!(refusal(HEADER), Some((1, TransferSampleDefect::Empty)));
}

#[test]
fn each_malformed_field_is_refused_with_its_line_and_kind() {
    let cases = [
        (
            "pipeline-first\t1048576\tread-to-write\tpipeline\t0\t100\n",
            TransferSampleDefect::FieldCount,
        ),
        (
            "sideways\t1048576\tread-to-write\tpipeline\t0\t100\t90\n",
            TransferSampleDefect::Order,
        ),
        (
            "pipeline-first\t1000\tread-to-write\tpipeline\t0\t100\t90\n",
            TransferSampleDefect::InputLength,
        ),
        (
            "pipeline-first\t1048576\tread-to-nowhere\tpipeline\t0\t100\t90\n",
            TransferSampleDefect::Operation,
        ),
        (
            "pipeline-first\t1048576\tread-to-write\tshortcut\t0\t100\t90\n",
            TransferSampleDefect::Path,
        ),
        (
            "pipeline-first\t1048576\tread-to-write\tpipeline\t0\t0100\t90\n",
            TransferSampleDefect::Number,
        ),
        (
            "pipeline-first\t1048576\tread-to-write\tpipeline\t0\t+100\t90\n",
            TransferSampleDefect::Number,
        ),
        // The pair and process CPU columns share `decimal` with elapsed time.
        (
            "pipeline-first\t1048576\tread-to-write\tpipeline\t01\t100\t90\n",
            TransferSampleDefect::Number,
        ),
        (
            "pipeline-first\t1048576\tread-to-write\tpipeline\t0\t100\t9x\n",
            TransferSampleDefect::Number,
        ),
    ];
    for (line, kind) in cases {
        assert_eq!(
            refusal(&format!("{HEADER}{line}")),
            Some((2, kind)),
            "{line:?}"
        );
    }
}

#[test]
fn a_second_order_in_one_file_is_refused() {
    let other = "copy-loop-first\t1048576\tread-to-write\tpipeline\t1\t100\t90\n";

    assert_eq!(
        refusal(&format!("{HEADER}{LINE}{other}")),
        Some((3, TransferSampleDefect::MixedOrder))
    );
}

#[test]
fn a_repeated_pair_index_is_refused() {
    assert_eq!(
        refusal(&format!("{HEADER}{LINE}{LINE}")),
        Some((3, TransferSampleDefect::DuplicatePair))
    );
}

/// BLAKE3 digests of the committed raw sample files, run 1 to 5. They were
/// computed from the committed bytes after those bytes matched the SHA-256
/// digests recorded at measurement time (evidence README, `f46b161a`).
const SAMPLE_BLAKE3: [&str; 5] = [
    "c012efc4aeda18f57a2416d7e4f047f7865a8f3254f7c65315c7ef404923b1a3",
    "7d847cdf3ce2f4ea65f813e8f0c4dc26b04f399c5aa22d949d155ded1786ac8d",
    "ffa1a83dc876e9823f454476d0a69253c1de9c72fbdbb00bbe0254e8af9548f3",
    "7cac17965d16027e4e6448924e9e01dd2342c58ec7c51a7dba0d487fbd5b814f",
    "0ee3f39be7ae36fe0582ce03fefef6fceb0d8ac31321e0a1ea107dd4ce18962b",
];

#[test]
fn the_committed_raw_samples_are_the_recorded_bytes() -> Result<(), Box<dyn Error>> {
    let mut changed = Vec::new();
    for (run, expected) in (1..=5).zip(SAMPLE_BLAKE3) {
        let bytes = fs::read(evidence().join(format!("run-{run}/samples.tsv")))?;
        let observed = blake3::hash(&bytes).to_hex();
        if observed.as_str() != expected {
            changed.push((run, observed.to_string()));
        }
    }

    assert_eq!(
        changed,
        [],
        "committed samples.tsv differs from its pinned BLAKE3 digest (run, observed)"
    );
    Ok(())
}

#[test]
fn input_past_the_byte_bound_is_refused_without_being_admitted() {
    let text = format!("{HEADER}{LINE}");
    let exact = u64::try_from(text.len()).unwrap_or(u64::MAX);

    let within = read_bounded(text.as_bytes(), exact);
    let beyond = read_bounded(text.as_bytes(), exact.saturating_sub(1));

    assert!(within.is_ok(), "{within:?}");
    assert!(
        matches!(beyond, Err(TransferSampleError::InputTooLarge { limit }) if limit == exact.saturating_sub(1)),
        "{beyond:?}"
    );
}

/// A reader that fails after its header line.
struct FailingReader {
    header_sent: bool,
}

impl std::io::Read for FailingReader {
    fn read(&mut self, buffer: &mut [u8]) -> std::io::Result<usize> {
        if self.header_sent {
            return Err(std::io::Error::other("disk went away"));
        }
        self.header_sent = true;
        let header = HEADER.as_bytes();
        let length = header.len().min(buffer.len());
        buffer
            .get_mut(..length)
            .zip(header.get(..length))
            .map_or(Ok(0), |(target, source)| {
                target.copy_from_slice(source);
                Ok(length)
            })
    }
}

#[test]
fn a_read_failure_is_refused_with_its_source() {
    let input = BufReader::with_capacity(HEADER.len(), FailingReader { header_sent: false });

    let outcome = read(input);

    assert!(
        matches!(&outcome, Err(TransferSampleError::Input { source }) if source.to_string() == "disk went away"),
        "{outcome:?}"
    );
}

/// Two valid rows whose last value, `90`, sits at the very end of the input.
fn two_rows(line_end: &str) -> String {
    let rows = [
        HEADER.trim_end(),
        LINE.trim_end(),
        "pipeline-first\t1048576\tread-to-write\tpipeline\t1\t100\t90",
    ];
    rows.map(|row| format!("{row}{line_end}")).concat()
}

/// Reads `text` under a limit `cut` bytes short of its full length, so the
/// bound truncates the input at `0` of the final `90` plus its line end.
fn read_cut(text: &str, cut: u64) -> Result<u64, TransferSampleError> {
    let total = u64::try_from(text.len()).unwrap_or(u64::MAX);
    let limit = total.saturating_sub(cut);
    read_bounded(text.as_bytes(), limit).map(|_| limit)
}

#[test]
fn crlf_input_cut_by_the_byte_bound_is_refused_not_truncated() {
    let text = two_rows("\r\n");

    let outcome = read_cut(&text, 4);

    let limit = u64::try_from(text.len())
        .unwrap_or(u64::MAX)
        .saturating_sub(4);
    assert!(
        matches!(outcome, Err(TransferSampleError::InputTooLarge { limit: refused }) if refused == limit),
        "{outcome:?}"
    );
}

#[test]
fn lf_input_cut_mid_number_by_the_byte_bound_is_refused() {
    let text = two_rows("\n");

    let outcome = read_cut(&text, 2);

    let limit = u64::try_from(text.len())
        .unwrap_or(u64::MAX)
        .saturating_sub(2);
    assert!(
        matches!(outcome, Err(TransferSampleError::InputTooLarge { limit: refused }) if refused == limit),
        "{outcome:?}"
    );
}

#[test]
fn crlf_input_of_exactly_the_byte_bound_is_admitted_whole() -> Result<(), TransferSampleError> {
    let text = two_rows("\r\n");
    let exact = u64::try_from(text.len()).unwrap_or(u64::MAX);

    let outcome = read_bounded(text.as_bytes(), exact);

    assert!(
        outcome.is_ok(),
        "input of exactly the bound was refused: {:?}",
        outcome.as_ref().err()
    );
    let (_, samples) = outcome?;

    assert_eq!(
        samples
            .iter()
            .map(|sample| sample.process_cpu_ns)
            .collect::<Vec<_>>(),
        [90, 90]
    );
    Ok(())
}

#[test]
fn a_line_of_many_fields_is_refused_without_memory_per_field() {
    let tabs = 1_000_000;
    let text = format!("{HEADER}{}\n", "\t".repeat(tabs));
    let mut outcome = None;

    let observed = allocation_counter::measure(|| {
        outcome = Some(read(text.as_bytes()).map(|_| ()));
    });

    assert!(
        matches!(
            outcome,
            Some(Err(TransferSampleError::MalformedSamples {
                line: 2,
                kind: TransferSampleDefect::FieldCount
            }))
        ),
        "{outcome:?}"
    );
    let ceiling = u64::try_from(4 * tabs).unwrap_or(u64::MAX);
    assert!(
        observed.bytes_max <= ceiling,
        "admitting a {tabs}-tab line held {} bytes at its peak, above {ceiling}",
        observed.bytes_max
    );
}
