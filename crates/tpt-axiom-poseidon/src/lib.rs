//! # tpt-axiom-poseidon
//!
//! The Poseidon permutation over any `ff::PrimeField`, a 2-to-1 hash built
//! on it, a Merkle tree, and (behind the `halo2` feature) a circuit that
//! proves Merkle membership inside the halo2 backend's field.
//!
//! Poseidon is a *field-native* hash: its S-box `x ↦ x⁵` and its linear layer
//! operate modulo the field prime. The integer IR of `tpt-axiom-ir` cannot
//! express that — a wrapped product is exactly the thing its
//! `MAX_FAITHFUL_BITS` rule forbids — so the hash lives here, as its own
//! arithmetic, and the circuit constrains it gate by gate.
//!
//! ## Parameters
//!
//! Round constants and the MDS matrix come from the reference procedure: a
//! Grain-SR LFSR, self-shrinking bit selection, rejection sampling into the
//! field, and a Cauchy matrix `1/(xᵢ + yⱼ)`. Width 3 (two inputs and a
//! capacity element) uses `R_F = 8` full rounds and `R_P = 57` partial rounds.
//! Those are circomlib's BN254 counts, which carry margin over the minimum for
//! a 254–255-bit field; the hash is checked against circomlib's published
//! `poseidon(1, 2)` vector in `tests/vectors.rs`.
//!
//! ## What this is not
//!
//! Not audited. The parameter procedure follows the published reference but
//! the check is one test vector, not a full cryptanalysis. See `SECURITY.md`.
//!
//! ```
//! use halo2curves::bn256::Fr;
//! use tpt_axiom_poseidon::{MerkleTree, Poseidon};
//!
//! // Hash two leaves, and check the tree's root is that hash.
//! let poseidon = Poseidon::<Fr>::width3();
//! let leaves = [Fr::from(1_u64), Fr::from(2_u64)];
//! let tree = MerkleTree::new(&leaves);
//! assert_eq!(tree.root(), poseidon.hash2(leaves[0], leaves[1]));
//! ```

#![forbid(unsafe_code)]

mod grain;
mod merkle;

#[cfg(feature = "halo2")]
pub mod halo2;

use ff::PrimeField;

pub use merkle::{MerkleProof, MerkleTree};

/// The state width used for two-to-one compression: capacity plus two inputs.
pub const WIDTH: usize = 3;

/// One recorded step of the permutation, enough to lay it out as circuit rows.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Step<F> {
    /// A full S-box on one element: `x = input + rc`, then `x² `, `x⁴`, `x⁵`.
    Sbox {
        /// The element's value entering the round.
        input: F,
        /// The round constant added to it.
        rc: F,
        /// `input + rc`.
        x: F,
        /// `x²`.
        x2: F,
        /// `x⁴`.
        x4: F,
        /// `x⁵`, the S-box output.
        x5: F,
    },
    /// An element that skips the S-box in a partial round; its output is `x`.
    Pass {
        /// The element's value entering the round.
        input: F,
        /// The round constant added to it.
        rc: F,
        /// `input + rc`, which is also the output.
        x: F,
    },
    /// One row of the linear layer: `out = Σⱼ mds[row][j] · y[j]`.
    Mix {
        /// The output row index `i` of the MDS matrix.
        row: usize,
        /// The round's S-box outputs (or pass-through values), `y[j]`.
        y: Vec<F>,
        /// The new value of state element `row`.
        out: F,
    },
}

/// The Poseidon permutation of a fixed width and round schedule.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Poseidon<F: PrimeField> {
    width: usize,
    full_rounds: usize,
    partial_rounds: usize,
    round_constants: Vec<F>,
    mds: Vec<Vec<F>>,
}

impl<F: PrimeField> Poseidon<F> {
    /// The width-3 instance used for two-to-one compression, with `R_F = 8`
    /// and `R_P = 57`.
    #[must_use]
    pub fn width3() -> Self {
        Self::new(WIDTH, 8, 57)
    }

    /// Generates the parameters for the given width and round counts.
    ///
    /// # Panics
    /// Panics if `width < 2`, or if `full_rounds` is zero or odd (the
    /// schedule splits full rounds evenly around the partial ones).
    #[must_use]
    pub fn new(width: usize, full_rounds: usize, partial_rounds: usize) -> Self {
        assert!(width >= 2, "Poseidon needs a width of at least 2");
        assert!(
            full_rounds > 0 && full_rounds % 2 == 0,
            "full rounds must be a positive even number"
        );
        let (round_constants, mds) = grain::generate::<F>(width, full_rounds, partial_rounds);
        Self {
            width,
            full_rounds,
            partial_rounds,
            round_constants,
            mds,
        }
    }

    /// The state width.
    #[must_use]
    pub const fn width(&self) -> usize {
        self.width
    }

    /// The number of full rounds (split evenly before and after the partial rounds).
    #[must_use]
    pub const fn full_rounds(&self) -> usize {
        self.full_rounds
    }

    /// The number of partial rounds.
    #[must_use]
    pub const fn partial_rounds(&self) -> usize {
        self.partial_rounds
    }

    /// The round constants, `width` per round, in round order.
    #[must_use]
    pub fn round_constants(&self) -> &[F] {
        &self.round_constants
    }

    /// The MDS matrix, row-major.
    #[must_use]
    pub fn mds(&self) -> &[Vec<F>] {
        &self.mds
    }

    /// Applies the permutation to `state` in place.
    ///
    /// # Panics
    /// Panics if `state.len()` is not the parameter width.
    pub fn permute(&self, state: &mut [F]) {
        let _ = self.permute_traced(state);
    }

    /// Applies the permutation and returns the trace of every step, in the
    /// order a circuit must lay them out.
    ///
    /// # Panics
    /// Panics if `state.len()` is not the parameter width.
    pub fn permute_traced(&self, state: &mut [F]) -> Vec<Step<F>> {
        assert_eq!(
            state.len(),
            self.width,
            "state must have the parameter width"
        );
        let half = self.full_rounds / 2;
        let total = self.full_rounds + self.partial_rounds;
        let mut trace = Vec::with_capacity(total * 2 * self.width);
        for round in 0..total {
            let full = round < half || round >= half + self.partial_rounds;
            let mut y = vec![F::ZERO; self.width];
            for (j, slot) in y.iter_mut().enumerate() {
                let rc = self.round_constants[round * self.width + j];
                let input = state[j];
                let x = input + rc;
                if full || j == 0 {
                    let x2 = x.square();
                    let x4 = x2.square();
                    let x5 = x4 * x;
                    trace.push(Step::Sbox {
                        input,
                        rc,
                        x,
                        x2,
                        x4,
                        x5,
                    });
                    *slot = x5;
                } else {
                    trace.push(Step::Pass { input, rc, x });
                    *slot = x;
                }
            }
            for (row, (mds_row, slot)) in self.mds.iter().zip(state.iter_mut()).enumerate() {
                let out = mds_row
                    .iter()
                    .zip(&y)
                    .fold(F::ZERO, |acc, (&m, &yj)| acc + m * yj);
                trace.push(Step::Mix {
                    row,
                    y: y.clone(),
                    out,
                });
                *slot = out;
            }
        }
        trace
    }

    /// Two-to-one compression: the permutation of `[0, left, right]`, output
    /// element 0. This is the convention circomlib's `Poseidon(2)` uses.
    ///
    /// # Panics
    /// Panics if the parameters are not width 3.
    #[must_use]
    pub fn hash2(&self, left: F, right: F) -> F {
        self.trace2(left, right).0
    }

    /// [`Self::hash2`] together with the permutation trace, for circuits.
    ///
    /// # Panics
    /// Panics if the parameters are not width 3.
    #[must_use]
    pub fn trace2(&self, left: F, right: F) -> (F, Vec<Step<F>>) {
        assert_eq!(self.width, WIDTH, "two-to-one compression needs width 3");
        let mut state = [F::ZERO, left, right];
        let trace = self.permute_traced(&mut state);
        (state[0], trace)
    }
}
