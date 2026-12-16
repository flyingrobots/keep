//! Laws for the sampled transfer comparison's schedule.

use super::{TransferSample, TransferSampleSettings, collect};
use crate::{TransferOperation, TransferPath, TransferRunOrder, TransferSampleError};

fn coordinates(samples: &[TransferSample]) -> Vec<(usize, TransferOperation, TransferPath, usize)> {
    samples
        .iter()
        .map(|sample| (sample.length, sample.operation, sample.path, sample.pair))
        .collect()
}

#[test]
fn every_pair_runs_the_lead_path_first_at_every_length_and_operation()
-> Result<(), TransferSampleError> {
    use TransferOperation::{CopyToWrite, ReadToWrite};
    use TransferPath::{CopyLoop, Pipeline};
    const MIB: usize = 1_048_576;
    const FOUR_MIB: usize = 4_194_304;
    let settings = TransferSampleSettings::new(1, 0)?;

    let samples = collect(TransferRunOrder::CopyLoopFirst, settings)?;

    assert_eq!(
        coordinates(&samples),
        [
            (MIB, ReadToWrite, CopyLoop, 0),
            (MIB, ReadToWrite, Pipeline, 0),
            (MIB, CopyToWrite, CopyLoop, 0),
            (MIB, CopyToWrite, Pipeline, 0),
            (FOUR_MIB, ReadToWrite, CopyLoop, 0),
            (FOUR_MIB, ReadToWrite, Pipeline, 0),
            (FOUR_MIB, CopyToWrite, CopyLoop, 0),
            (FOUR_MIB, CopyToWrite, Pipeline, 0),
        ]
    );
    assert!(samples.iter().all(|sample| sample.elapsed_ns > 0));
    Ok(())
}

#[test]
fn sample_settings_refuse_counts_outside_their_bounds() {
    assert!(matches!(
        TransferSampleSettings::new(0, 0),
        Err(TransferSampleError::InvalidSampleCount {
            minimum: 1,
            maximum: 100_000,
            observed: 0,
        })
    ));
    assert!(matches!(
        TransferSampleSettings::new(100_001, 0),
        Err(TransferSampleError::InvalidSampleCount {
            minimum: 1,
            maximum: 100_000,
            observed: 100_001,
        })
    ));
    assert!(matches!(
        TransferSampleSettings::new(1, 10_001),
        Err(TransferSampleError::InvalidWarmupCount {
            maximum: 10_000,
            observed: 10_001,
        })
    ));
}
