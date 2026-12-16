//! Laws for the sampled transfer comparison's distribution summary.

use super::Distribution;
use crate::TransferSampleError;

#[test]
fn percentiles_are_nearest_rank_samples_of_one_hundred_values() -> Result<(), TransferSampleError> {
    let mut samples: Vec<u128> = (1..=100).rev().collect();

    let summary = Distribution::of(&mut samples)?;

    assert_eq!(
        summary,
        Distribution {
            p50: 50,
            p90: 90,
            p99: 99,
            maximum: 100,
        }
    );
    Ok(())
}

#[test]
fn percentile_rank_rounds_up_rather_than_interpolating() -> Result<(), TransferSampleError> {
    // n = 7: ranks ceil(3.5) = 4, ceil(6.3) = 7, ceil(6.93) = 7.
    let mut samples = [700_u128, 100, 600, 200, 500, 300, 400];

    let summary = Distribution::of(&mut samples)?;

    assert_eq!(
        summary,
        Distribution {
            p50: 400,
            p90: 700,
            p99: 700,
            maximum: 700,
        }
    );
    Ok(())
}

#[test]
fn one_sample_is_every_percentile() -> Result<(), TransferSampleError> {
    let mut samples = [42_u128];

    let summary = Distribution::of(&mut samples)?;

    assert_eq!(
        summary,
        Distribution {
            p50: 42,
            p90: 42,
            p99: 42,
            maximum: 42,
        }
    );
    Ok(())
}

#[test]
fn the_maximum_is_the_largest_sample_beyond_p99() -> Result<(), TransferSampleError> {
    // n = 200: p99 is rank 198; one outlier above it is the maximum only.
    let mut samples: Vec<u128> = (1..=199).collect();
    samples.push(u128::MAX);

    let summary = Distribution::of(&mut samples)?;

    assert_eq!(summary.p99, 198);
    assert_eq!(summary.maximum, u128::MAX);
    Ok(())
}

#[test]
fn an_empty_distribution_is_refused() {
    let mut samples: [u128; 0] = [];

    assert!(matches!(
        Distribution::of(&mut samples),
        Err(TransferSampleError::EmptyDistribution)
    ));
}
