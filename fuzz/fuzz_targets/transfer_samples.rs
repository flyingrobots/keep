#![no_main]

//! This target owns bounded transfer-sample file admission fuzzing.
//!
//! The first four bytes choose the byte bound (little-endian `u32`), so the
//! campaign reaches the bound within its input ceiling; the rest is the
//! sample file. Admission must never exceed the bound, and an admitted file
//! must rewrite to bytes that admit again and rewrite identically.

use keep_benchmark::TransferSampleRecord;
use libfuzzer_sys::fuzz_target;

fuzz_target!(|bytes: &[u8]| {
    let Some((prefix, input)) = bytes.split_first_chunk::<4>() else {
        return;
    };
    let limit = u64::from(u32::from_le_bytes(*prefix));
    if let Ok(record) = TransferSampleRecord::read_samples_within(input, limit) {
        let length = u64::try_from(input.len()).unwrap_or(u64::MAX);
        assert!(
            length <= limit,
            "admitted {length} bytes past a {limit}-byte bound"
        );
        let first = rewrite(&record);
        let again = TransferSampleRecord::read_samples(first.as_slice());
        assert!(again.is_ok(), "a rewritten record was refused");
        if let Ok(again) = again {
            assert!(
                rewrite(&again) == first,
                "a rewritten record did not rewrite identically"
            );
        }
    }
});

fn rewrite(record: &TransferSampleRecord) -> Vec<u8> {
    let mut output = Vec::new();
    let written = record.write_samples(&mut output);
    assert!(written.is_ok(), "an admitted record could not be written");
    output
}
