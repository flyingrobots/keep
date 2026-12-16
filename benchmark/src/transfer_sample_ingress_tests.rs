//! Laws for admitting recorded sample files, and the reproduction law that
//! recomputes the committed #72 summary from the committed raw samples.

use std::error::Error;
use std::fs::{self, File};
use std::io::BufReader;
use std::path::PathBuf;

use super::read;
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
