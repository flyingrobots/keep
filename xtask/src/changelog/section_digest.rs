//! This module owns the SHA-256 digest (FIPS 180-4) that a release-inputs
//! record stores beside each section text, so a reader can see that the text
//! it holds is the text that was rendered.
//!
//! The digest is an audit aid, not an identity primitive, and is computed in
//! this repository rather than through a new dependency. It is held to the
//! FIPS 180-4 example vectors by its tests.

use std::fmt::Write as _;

const INITIAL_STATE: [u32; 8] = [
    0x6a09_e667,
    0xbb67_ae85,
    0x3c6e_f372,
    0xa54f_f53a,
    0x510e_527f,
    0x9b05_688c,
    0x1f83_d9ab,
    0x5be0_cd19,
];

const ROUND_CONSTANTS: [u32; 64] = [
    0x428a_2f98,
    0x7137_4491,
    0xb5c0_fbcf,
    0xe9b5_dba5,
    0x3956_c25b,
    0x59f1_11f1,
    0x923f_82a4,
    0xab1c_5ed5,
    0xd807_aa98,
    0x1283_5b01,
    0x2431_85be,
    0x550c_7dc3,
    0x72be_5d74,
    0x80de_b1fe,
    0x9bdc_06a7,
    0xc19b_f174,
    0xe49b_69c1,
    0xefbe_4786,
    0x0fc1_9dc6,
    0x240c_a1cc,
    0x2de9_2c6f,
    0x4a74_84aa,
    0x5cb0_a9dc,
    0x76f9_88da,
    0x983e_5152,
    0xa831_c66d,
    0xb003_27c8,
    0xbf59_7fc7,
    0xc6e0_0bf3,
    0xd5a7_9147,
    0x06ca_6351,
    0x1429_2967,
    0x27b7_0a85,
    0x2e1b_2138,
    0x4d2c_6dfc,
    0x5338_0d13,
    0x650a_7354,
    0x766a_0abb,
    0x81c2_c92e,
    0x9272_2c85,
    0xa2bf_e8a1,
    0xa81a_664b,
    0xc24b_8b70,
    0xc76c_51a3,
    0xd192_e819,
    0xd699_0624,
    0xf40e_3585,
    0x106a_a070,
    0x19a4_c116,
    0x1e37_6c08,
    0x2748_774c,
    0x34b0_bcb5,
    0x391c_0cb3,
    0x4ed8_aa4a,
    0x5b9c_ca4f,
    0x682e_6ff3,
    0x748f_82ee,
    0x78a5_636f,
    0x84c8_7814,
    0x8cc7_0208,
    0x90be_fffa,
    0xa450_6ceb,
    0xbef9_a3f7,
    0xc671_78f2,
];

/// Returns the lowercase hex SHA-256 digest of `bytes`, or `None` for input
/// longer than SHA-256 can length-encode.
pub(super) fn sha256_hex(bytes: &[u8]) -> Option<String> {
    let bit_length = u64::try_from(bytes.len()).ok()?.checked_mul(8)?;
    let mut message = bytes.to_vec();
    message.push(0x80);
    while message.len() % 64 != 56 {
        message.push(0);
    }
    message.extend_from_slice(&bit_length.to_be_bytes());
    let mut state = INITIAL_STATE;
    for block in message.chunks_exact(64) {
        compress(&mut state, block);
    }
    let mut hex = String::with_capacity(64);
    for word in state {
        write!(hex, "{word:08x}").ok()?;
    }
    Some(hex)
}

fn compress(state: &mut [u32; 8], block: &[u8]) {
    let mut schedule = [0_u32; 16];
    for (word, bytes) in schedule.iter_mut().zip(block.chunks_exact(4)) {
        *word = bytes
            .iter()
            .fold(0_u32, |word, byte| word.wrapping_shl(8) | u32::from(*byte));
    }
    let mut working = *state;
    for constant in ROUND_CONSTANTS {
        round(&mut working, constant, schedule[0]);
        schedule = next_schedule(schedule);
    }
    for (word, added) in state.iter_mut().zip(working) {
        *word = word.wrapping_add(added);
    }
}

/// Advances the sixteen-word message schedule window by one word.
const fn next_schedule(window: [u32; 16]) -> [u32; 16] {
    let small_zero =
        window[1].rotate_right(7) ^ window[1].rotate_right(18) ^ window[1].wrapping_shr(3);
    let small_one =
        window[14].rotate_right(17) ^ window[14].rotate_right(19) ^ window[14].wrapping_shr(10);
    let next = window[0]
        .wrapping_add(small_zero)
        .wrapping_add(window[9])
        .wrapping_add(small_one);
    let mut shifted = window;
    shifted.rotate_left(1);
    shifted[15] = next;
    shifted
}

#[expect(
    clippy::many_single_char_names,
    reason = "FIPS 180-4 names the eight working variables a to h"
)]
const fn round(working: &mut [u32; 8], constant: u32, word: u32) {
    let [a, b, c, d, e, f, g, h] = *working;
    let big_one = e.rotate_right(6) ^ e.rotate_right(11) ^ e.rotate_right(25);
    let choose = (e & f) ^ (!e & g);
    let first = h
        .wrapping_add(big_one)
        .wrapping_add(choose)
        .wrapping_add(constant)
        .wrapping_add(word);
    let big_zero = a.rotate_right(2) ^ a.rotate_right(13) ^ a.rotate_right(22);
    let majority = (a & b) ^ (a & c) ^ (b & c);
    let second = big_zero.wrapping_add(majority);
    *working = [
        first.wrapping_add(second),
        a,
        b,
        c,
        d.wrapping_add(first),
        e,
        f,
        g,
    ];
}

#[cfg(test)]
mod tests {
    use super::sha256_hex;

    #[test]
    fn the_digest_matches_the_fips_180_4_example_vectors() {
        for (input, expected) in [
            (
                String::new(),
                "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855",
            ),
            (
                String::from("abc"),
                "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad",
            ),
            (
                String::from("abcdbcdecdefdefgefghfghighijhijkijkljklmklmnlmnomnopnopq"),
                "248d6a61d20638b8e5c026930c3e6039a33ce45964ff2167f6ecedd419db06c1",
            ),
            (
                "a".repeat(1_000_000),
                "cdc76e5c9914fb9281a1c7e284d73e67f1809a48a497200e046d39ccc7112cd0",
            ),
        ] {
            assert_eq!(sha256_hex(input.as_bytes()).as_deref(), Some(expected));
        }
    }

    #[test]
    fn inputs_on_either_side_of_the_padding_boundary_digest_differently() {
        let fifty_five = sha256_hex(&[0x61; 55]);
        let fifty_six = sha256_hex(&[0x61; 56]);
        assert_eq!(
            fifty_five.as_deref(),
            Some("9f4390f8d30c2dd92ec9f095b65e2b9ae9b0a925a5258e241c9f1e910f734318")
        );
        assert_eq!(
            fifty_six.as_deref(),
            Some("b35439a4ac6f0948b6d6f9e3c6af0f5f590ce20f1bde7090ef7970686ec6738a")
        );
    }
}
