#![no_main]

//! This target owns strict Architecture Witness decoding and canonicality fuzzing.

use libfuzzer_sys::fuzz_target;
use xtask::architecture_witness::ArchitectureWitness;

fuzz_target!(|bytes: &[u8]| {
    if let Ok(witness) = ArchitectureWitness::decode(bytes) {
        let canonical = witness.to_canonical_json();
        assert_eq!(
            canonical, bytes,
            "an admitted witness has a second spelling"
        );
        assert_eq!(ArchitectureWitness::decode(&canonical), Ok(witness));
    }
});
