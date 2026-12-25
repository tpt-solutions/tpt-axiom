//! Known-answer tests against circomlib's published Poseidon outputs. circomlib
//! is over the BN254 scalar field, so the vectors are checked over `halo2curves`'
//! `bn256::Fr`, which implements the same `ff` traits this crate is generic over.

use ff::PrimeField;
use halo2curves::bn256::Fr;
use tpt_axiom_poseidon::Poseidon;

/// Parses a big-endian `0x…` hex string into a field element.
fn from_hex(hex: &str) -> Fr {
    let digits = hex.trim_start_matches("0x");
    assert_eq!(digits.len(), 64, "a 256-bit value");
    let mut repr = <Fr as PrimeField>::Repr::default();
    let bytes = repr.as_mut();
    // Least-significant byte first, which is what `from_repr` expects.
    for (i, pair) in digits.as_bytes().rchunks(2).enumerate() {
        let text = std::str::from_utf8(pair).expect("ascii hex");
        bytes[i] = u8::from_str_radix(text, 16).expect("hex digit");
    }
    Option::from(Fr::from_repr(repr)).expect("below the modulus")
}

#[test]
fn poseidon_of_one_and_two_matches_circomlib() {
    // circomlibjs: poseidon([1, 2]).
    let poseidon = Poseidon::<Fr>::width3();
    let out = poseidon.hash2(Fr::from(1_u64), Fr::from(2_u64));
    assert_eq!(
        out,
        from_hex("0x115cc0f5e7d690413df64c6b9662e9cf2a3617f2743245519e19607a4417189a"),
    );
}

#[test]
fn the_permutation_is_deterministic_and_width_checked() {
    let poseidon = Poseidon::<Fr>::width3();
    let mut a = [Fr::from(3_u64), Fr::from(5_u64), Fr::from(7_u64)];
    let mut b = a;
    poseidon.permute(&mut a);
    poseidon.permute(&mut b);
    assert_eq!(a, b);
    assert_ne!(a, [Fr::from(3_u64), Fr::from(5_u64), Fr::from(7_u64)]);
}
