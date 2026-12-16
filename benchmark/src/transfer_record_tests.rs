//! Laws for the sampled transfer comparison's written evidence.

use super::TransferSampleRecord;
use crate::transfer_sample::{INPUT_LENGTHS, OPERATIONS, TransferSample};
use crate::{TransferOperation, TransferPath, TransferRunOrder, TransferSampleError};

/// Elapsed and process CPU nanoseconds of four pairs, per path.
const PIPELINE: [(u128, u128); 4] = [(103, 53), (100, 50), (102, 52), (101, 51)];
const COPY_LOOP: [(u128, u128); 4] = [(200, 150), (203, 153), (201, 151), (202, 152)];

fn workload(length: usize, operation: TransferOperation) -> Vec<TransferSample> {
    let sample = |path, pair, (elapsed_ns, process_cpu_ns)| TransferSample {
        length,
        operation,
        path,
        pair,
        elapsed_ns,
        process_cpu_ns,
    };
    PIPELINE
        .into_iter()
        .zip(COPY_LOOP)
        .enumerate()
        .flat_map(|(pair, (pipeline, copy_loop))| {
            [
                sample(TransferPath::Pipeline, pair, pipeline),
                sample(TransferPath::CopyLoop, pair, copy_loop),
            ]
        })
        .collect()
}

fn complete_record() -> TransferSampleRecord {
    let samples = INPUT_LENGTHS
        .into_iter()
        .flat_map(|length| OPERATIONS.map(|operation| workload(length, operation)))
        .flatten()
        .collect();
    TransferSampleRecord {
        order: TransferRunOrder::PipelineFirst,
        samples,
    }
}

fn written(write: impl FnOnce(&mut Vec<u8>) -> Result<(), TransferSampleError>) -> Vec<String> {
    let mut output = Vec::new();
    let outcome = write(&mut output);
    assert!(outcome.is_ok(), "writing to memory refused: {outcome:?}");
    String::from_utf8_lossy(&output)
        .lines()
        .map(str::to_owned)
        .collect()
}

#[test]
fn raw_samples_are_written_in_the_order_they_were_taken() {
    let record = complete_record();

    let lines = written(|output| record.write_samples(output));

    assert_eq!(lines.len(), 33);
    assert_eq!(
        lines.get(..3),
        Some(
            &[
                "order\tinput_bytes\toperation\tpath\tpair\telapsed_ns\tprocess_cpu_ns",
                "pipeline-first\t1048576\tread-to-write\tpipeline\t0\t103\t53",
                "pipeline-first\t1048576\tread-to-write\tcopy-loop\t0\t200\t150",
            ]
            .map(str::to_owned)[..]
        )
    );
}

#[test]
fn the_summary_labels_elapsed_and_process_cpu_time_separately() {
    let record = complete_record();

    let lines = written(|output| record.write_summary(output));

    // Two clocks for each of two paths, two operations and two lengths.
    assert_eq!(lines.len(), 17);
    assert_eq!(
        lines.get(..5),
        Some(
            &[
                "order\tinput_bytes\toperation\tpath\tclock\tsamples\tp50_ns\tp90_ns\tp99_ns\tmax_ns",
                "pipeline-first\t1048576\tread-to-write\tpipeline\telapsed\t4\t101\t103\t103\t103",
                "pipeline-first\t1048576\tread-to-write\tpipeline\tprocess-cpu\t4\t51\t53\t53\t53",
                "pipeline-first\t1048576\tread-to-write\tcopy-loop\telapsed\t4\t201\t203\t203\t203",
                "pipeline-first\t1048576\tread-to-write\tcopy-loop\tprocess-cpu\t4\t151\t153\t153\t153",
            ]
            .map(str::to_owned)[..]
        )
    );
    assert_eq!(
        lines.last().map(String::as_str),
        Some(
            "pipeline-first\t4194304\tcopy-to-write\tcopy-loop\tprocess-cpu\t4\t151\t153\t153\t153"
        )
    );
}

#[test]
fn a_workload_without_samples_refuses_the_summary() {
    let record = TransferSampleRecord {
        order: TransferRunOrder::CopyLoopFirst,
        samples: workload(1_048_576, TransferOperation::ReadToWrite),
    };
    let mut output = Vec::new();

    let summary = record.write_summary(&mut output);

    assert!(matches!(
        summary,
        Err(TransferSampleError::EmptyDistribution)
    ));
}
