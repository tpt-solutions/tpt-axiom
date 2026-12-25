//! Parameter generation for Poseidon, following the reference procedure.
//!
//! 1. Seed an 80-bit Grain-SR LFSR with the instance description: field type
//!    (prime, `01`), S-box (`x^α`, `0000`), field size `n`, width `t`, `R_F`,
//!    `R_P`, then thirty `1` bits. Clock 160 times to discard the start-up.
//! 2. Draw bits by *self-shrinking selection*: clock twice, and keep the
//!    second bit only when the first is `1`.
//! 3. A field element is `n` selected bits read as a big-endian integer,
//!    redrawn whenever the integer is not below the prime.
//! 4. The `(R_F + R_P)·t` round constants come first, in round order, each by
//!    rejection (step 3).
//! 5. The Cauchy matrix uses a different rule. Each of the `2t` values is the
//!    `n`-bit integer read from the stream *reduced modulo p* (no rejection).
//!    The whole set is redrawn if any value repeats or any `xᵢ + yⱼ = 0`.
//!    Then `M[i][j] = 1/(xᵢ + yⱼ)`.
//!
//! The split rule is what the reference implementation does; using rejection
//! for the matrix as well produces a different permutation (verified against
//! circomlib's test vectors in `tests/vectors.rs`).

use ff::{Field, PrimeField};

/// The Grain-SR state: 80 bits, one per byte for clarity over packing.
struct Grain {
    state: [u8; 80],
}

impl Grain {
    /// The generator for the instance described by these parameters.
    fn new<F: PrimeField>(width: usize, full_rounds: usize, partial_rounds: usize) -> Self {
        let mut bits: Vec<u8> = Vec::with_capacity(80);
        push_bits(&mut bits, 0b01, 2); // prime field GF(p)
        push_bits(&mut bits, 0b0000, 4); // S-box x^α
        push_bits(&mut bits, u64::from(F::NUM_BITS), 12);
        push_bits(&mut bits, width as u64, 12);
        push_bits(&mut bits, full_rounds as u64, 10);
        push_bits(&mut bits, partial_rounds as u64, 10);
        bits.extend(std::iter::repeat_n(1_u8, 30));
        let state: [u8; 80] = bits
            .try_into()
            .unwrap_or_else(|_| unreachable!("the instance description is exactly 80 bits"));
        let mut grain = Self { state };
        for _ in 0..160 {
            grain.clock();
        }
        grain
    }

    /// One LFSR step; returns the bit shifted in.
    fn clock(&mut self) -> u8 {
        let s = &mut self.state;
        let new = s[62] ^ s[51] ^ s[38] ^ s[23] ^ s[13] ^ s[0];
        s.copy_within(1.., 0);
        s[79] = new;
        new
    }

    /// The next self-shrinking output bit.
    fn bit(&mut self) -> u8 {
        loop {
            let select = self.clock();
            let value = self.clock();
            if select == 1 {
                return value;
            }
        }
    }

    /// The next field element reduced modulo p: `n` selected bits read as a
    /// big-endian integer, with no rejection.
    fn reduced_element<F: PrimeField>(&mut self) -> F {
        let mut value = F::ZERO;
        for _ in 0..F::NUM_BITS {
            value = value.double() + F::from(u64::from(self.bit()));
        }
        value
    }

    /// The next field element, by rejection sampling of `n`-bit integers.
    fn field_element<F: PrimeField>(&mut self) -> F {
        let n = F::NUM_BITS as usize;
        loop {
            let mut repr = F::Repr::default();
            let bytes = repr.as_mut();
            // Bit `i` (0 = most significant) has weight 2^(n−1−i).
            for i in 0..n {
                if self.bit() == 1 {
                    let position = n - 1 - i;
                    bytes[position / 8] |= 1 << (position % 8);
                }
            }
            if let Some(value) = Option::<F>::from(F::from_repr(repr)) {
                return value;
            }
        }
    }
}

/// Appends `count` bits of `value`, most significant first.
fn push_bits(bits: &mut Vec<u8>, value: u64, count: u32) {
    for shift in (0..count).rev() {
        bits.push(u8::try_from((value >> shift) & 1).unwrap_or(0));
    }
}

/// The round constants and MDS matrix for one parameter set.
pub fn generate<F: PrimeField>(
    width: usize,
    full_rounds: usize,
    partial_rounds: usize,
) -> (Vec<F>, Vec<Vec<F>>) {
    let mut grain = Grain::new::<F>(width, full_rounds, partial_rounds);
    let round_constants: Vec<F> = (0..(full_rounds + partial_rounds) * width)
        .map(|_| grain.field_element::<F>())
        .collect();
    let mds = loop {
        let xs: Vec<F> = (0..width).map(|_| grain.reduced_element::<F>()).collect();
        let ys: Vec<F> = (0..width).map(|_| grain.reduced_element::<F>()).collect();
        if distinct(&xs) && distinct(&ys) && sums_nonzero(&xs, &ys) {
            break cauchy(&xs, &ys);
        }
    };
    (round_constants, mds)
}

fn distinct<F: PartialEq>(values: &[F]) -> bool {
    values
        .iter()
        .enumerate()
        .all(|(i, a)| values[i + 1..].iter().all(|b| a != b))
}

fn sums_nonzero<F: Field>(xs: &[F], ys: &[F]) -> bool {
    xs.iter()
        .all(|x| ys.iter().all(|y| !bool::from((*x + y).is_zero())))
}

fn cauchy<F: Field>(xs: &[F], ys: &[F]) -> Vec<Vec<F>> {
    xs.iter()
        .map(|x| {
            ys.iter()
                .map(|y| {
                    // Non-zero sums are checked by `sums_nonzero`, so the
                    // inverse exists.
                    Option::<F>::from((*x + y).invert())
                        .unwrap_or_else(|| unreachable!("xᵢ + yⱼ ≠ 0 is checked first"))
                })
                .collect()
        })
        .collect()
}
