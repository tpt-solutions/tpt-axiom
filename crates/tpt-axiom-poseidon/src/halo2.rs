//! A halo2 circuit proving Merkle membership under the Poseidon hash.
//!
//! The statement is "the secret leaf sits under the public root". The prover
//! holds the leaf, the sibling at every level, and a direction bit per level
//! (1 when the running hash is the right child). The verifier holds only the
//! root. Each level is one Poseidon permutation over the circuit's field
//! (the pasta scalar field `Fp`), so the hash is native to the circuit and
//! costs field operations, not bit decomposition.
//!
//! # Layout
//!
//! Per level, in order:
//!
//! * one *zero* row, which fixes the capacity element to `0`;
//! * one *mux* row, which places the running hash and the sibling as
//!   `(left, right)` by the direction bit and constrains the bit to `{0, 1}`;
//! * for each of the `R_F + R_P` rounds, three *S-box* rows (full rounds) or
//!   one S-box row and two *pass* rows (partial rounds), then three *mix*
//!   rows for the linear layer.
//!
//! Round constants and MDS entries live in fixed columns, so they are part of
//! the verifying key and cannot be chosen by the prover.
//!
//! # Example
//!
//! ```no_run
//! use halo2_proofs::pasta::Fp;
//! use tpt_axiom_poseidon::{MerkleTree, Poseidon, halo2};
//!
//! let poseidon = Poseidon::<Fp>::width3();
//! let tree = MerkleTree::new(&[Fp::from(1), Fp::from(2), Fp::from(3), Fp::from(4)]);
//! let keys = halo2::keygen(&poseidon, tree.depth()).unwrap();
//! let proof = tree.proof(2).unwrap();
//! let bytes = halo2::prove(&keys, &poseidon, tree.leaf(2).unwrap(), &proof, tree.root()).unwrap();
//! assert!(halo2::verify(&keys, tree.root(), &bytes));
//! ```

use ff::Field;
use halo2_proofs::circuit::{Cell, Layouter, Region, SimpleFloorPlanner, Value};
use halo2_proofs::pasta::{Fp, vesta};
use halo2_proofs::plonk::{
    Advice, Circuit, Column, ConstraintSystem, Error, Expression, Fixed, Instance, ProvingKey,
    Selector, SingleVerifier, VerifyingKey, create_proof, keygen_pk, keygen_vk, verify_proof,
};
use halo2_proofs::poly::Rotation;
use halo2_proofs::poly::commitment::Params;
use halo2_proofs::transcript::{Blake2bRead, Blake2bWrite, Challenge255};
use rand::rngs::OsRng;

use crate::{MerkleProof, Poseidon};

/// Rows a single level of the path occupies, for these parameters.
const fn rows_per_level(poseidon: &Poseidon<Fp>) -> usize {
    // A zero row and a mux row, then six rows per round (3 S-box or pass rows
    // and 3 mix rows).
    2 + 6 * (poseidon.full_rounds() + poseidon.partial_rounds())
}

/// The smallest `k` whose `2^k` rows hold a path of `depth` levels, with
/// room for halo2's blinding rows.
#[must_use]
pub const fn required_k(poseidon: &Poseidon<Fp>, depth: usize) -> u32 {
    let rows = depth * rows_per_level(poseidon) + 16;
    let mut k = 1;
    while (1_usize << k) < rows {
        k += 1;
    }
    k
}

/// The columns and gates of the membership circuit.
#[derive(Clone, Debug)]
pub struct MembershipConfig {
    /// Five advice columns, reused by every row kind (see the gates).
    advice: [Column<Advice>; 5],
    /// The round constant of an S-box or pass row.
    rc: Column<Fixed>,
    /// One row of the MDS matrix, for a mix row.
    mds: [Column<Fixed>; 3],
    /// The public root.
    instance: Column<Instance>,
    q_zero: Selector,
    q_full: Selector,
    q_pass: Selector,
    q_mix: Selector,
    q_bits: Selector,
}

fn configure_membership(meta: &mut ConstraintSystem<Fp>) -> MembershipConfig {
    let advice = [(); 5].map(|()| meta.advice_column());
    let rc = meta.fixed_column();
    let mds = [(); 3].map(|()| meta.fixed_column());
    let instance = meta.instance_column();
    for column in advice {
        meta.enable_equality(column);
    }
    meta.enable_equality(instance);
    let q_zero = meta.selector();
    let q_full = meta.selector();
    let q_pass = meta.selector();
    let q_mix = meta.selector();
    let q_bits = meta.selector();

    meta.create_gate("zero capacity", |meta| {
        let q = meta.query_selector(q_zero);
        let c = meta.query_advice(advice[0], Rotation::cur());
        vec![q * c]
    });

    // x = s + rc; x² ; x⁴ ; x⁵ = x⁴·x.
    meta.create_gate("S-box", |meta| {
        let q = meta.query_selector(q_full);
        let s = meta.query_advice(advice[0], Rotation::cur());
        let x = meta.query_advice(advice[1], Rotation::cur());
        let x2 = meta.query_advice(advice[2], Rotation::cur());
        let x4 = meta.query_advice(advice[3], Rotation::cur());
        let x5 = meta.query_advice(advice[4], Rotation::cur());
        let c = meta.query_fixed(rc);
        vec![
            q.clone() * (x.clone() - (s + c)),
            q.clone() * (x2.clone() - x.clone() * x.clone()),
            q.clone() * (x4.clone() - x2.clone() * x2),
            q * (x5 - x4 * x),
        ]
    });

    // A pass element in a partial round: x = s + rc, and x is the output.
    meta.create_gate("partial pass", |meta| {
        let q = meta.query_selector(q_pass);
        let s = meta.query_advice(advice[0], Rotation::cur());
        let x = meta.query_advice(advice[1], Rotation::cur());
        let c = meta.query_fixed(rc);
        vec![q * (x - (s + c))]
    });

    // out = m₀·y₀ + m₁·y₁ + m₂·y₂ for one row of the MDS matrix.
    meta.create_gate("mix", |meta| {
        let q = meta.query_selector(q_mix);
        let y0 = meta.query_advice(advice[0], Rotation::cur());
        let y1 = meta.query_advice(advice[1], Rotation::cur());
        let y2 = meta.query_advice(advice[2], Rotation::cur());
        let out = meta.query_advice(advice[3], Rotation::cur());
        let m0 = meta.query_fixed(mds[0]);
        let m1 = meta.query_fixed(mds[1]);
        let m2 = meta.query_fixed(mds[2]);
        vec![q * (out - (m0 * y0 + m1 * y1 + m2 * y2))]
    });

    // left = cur + b·(sib − cur); right = cur + sib − left; b ∈ {0, 1}.
    meta.create_gate("mux", |meta| {
        let q = meta.query_selector(q_bits);
        let cur = meta.query_advice(advice[0], Rotation::cur());
        let sib = meta.query_advice(advice[1], Rotation::cur());
        let bit = meta.query_advice(advice[2], Rotation::cur());
        let left = meta.query_advice(advice[3], Rotation::cur());
        let right = meta.query_advice(advice[4], Rotation::cur());
        vec![
            q.clone() * bit.clone() * (bit.clone() - Expression::Constant(Fp::ONE)),
            q.clone() * (left.clone() - (cur.clone() + bit * (sib.clone() - cur.clone()))),
            q * (right - (cur + sib - left)),
        ]
    });

    MembershipConfig {
        advice,
        rc,
        mds,
        instance,
        q_zero,
        q_full,
        q_pass,
        q_mix,
        q_bits,
    }
}

/// An assigned cell together with its value.
#[derive(Clone, Copy, Debug)]
struct Node {
    cell: Cell,
    value: Value<Fp>,
}

/// Assigns one advice cell, optionally constraining it equal to `equal_to`.
fn place(
    region: &mut Region<'_, Fp>,
    column: Column<Advice>,
    offset: usize,
    value: Value<Fp>,
    equal_to: Option<Cell>,
) -> Result<Node, Error> {
    let assigned = region.assign_advice(|| "cell", column, offset, || value)?;
    let cell = assigned.cell();
    if let Some(other) = equal_to {
        region.constrain_equal(cell, other)?;
    }
    Ok(Node { cell, value })
}

/// Lays out one Poseidon permutation starting at `*row`, returning the new state.
fn permute(
    config: &MembershipConfig,
    region: &mut Region<'_, Fp>,
    row: &mut usize,
    poseidon: &Poseidon<Fp>,
    state: [Node; 3],
) -> Result<[Node; 3], Error> {
    let half = poseidon.full_rounds() / 2;
    let rounds = poseidon.full_rounds() + poseidon.partial_rounds();
    let mut state = state;
    for round in 0..rounds {
        let full = round < half || round >= half + poseidon.partial_rounds();
        let mut outs = Vec::with_capacity(3);
        for (lane, &input) in state.iter().enumerate() {
            let rc = poseidon.round_constants()[round * 3 + lane];
            let x_value = input.value.map(|v| v + rc);
            region.assign_fixed(|| "round constant", config.rc, *row, || Value::known(rc))?;
            place(
                region,
                config.advice[0],
                *row,
                input.value,
                Some(input.cell),
            )?;
            if full || lane == 0 {
                config.q_full.enable(region, *row)?;
                let x = place(region, config.advice[1], *row, x_value, None)?;
                let x2 = place(
                    region,
                    config.advice[2],
                    *row,
                    x.value.map(|v| v.square()),
                    None,
                )?;
                let x4 = place(
                    region,
                    config.advice[3],
                    *row,
                    x2.value.map(|v| v.square()),
                    None,
                )?;
                let x5 = place(
                    region,
                    config.advice[4],
                    *row,
                    x4.value.zip(x.value).map(|(a, b)| a * b),
                    None,
                )?;
                outs.push(x5);
            } else {
                config.q_pass.enable(region, *row)?;
                let x = place(region, config.advice[1], *row, x_value, None)?;
                outs.push(x);
            }
            *row += 1;
        }

        let mut next = [state[0]; 3];
        for (i, slot) in next.iter_mut().enumerate() {
            config.q_mix.enable(region, *row)?;
            for (j, &m) in poseidon.mds()[i].iter().enumerate() {
                region.assign_fixed(|| "mds", config.mds[j], *row, || Value::known(m))?;
            }
            for (j, out) in outs.iter().enumerate() {
                place(region, config.advice[j], *row, out.value, Some(out.cell))?;
            }
            let mds_row = &poseidon.mds()[i];
            let y = outs[0]
                .value
                .zip(outs[1].value)
                .zip(outs[2].value)
                .map(|((a, b), c)| mds_row[0] * a + mds_row[1] * b + mds_row[2] * c);
            *slot = place(region, config.advice[3], *row, y, None)?;
            *row += 1;
        }
        state = next;
    }
    Ok(state)
}

/// One level of the authentication path, as witnessed.
#[derive(Clone, Copy, Debug)]
pub struct PathStep {
    /// The sibling at this level.
    pub sibling: Value<Fp>,
    /// `true` when the running hash is the right child at this level.
    pub current_is_right: Value<bool>,
}

impl PathStep {
    const fn unknown() -> Self {
        Self {
            sibling: Value::unknown(),
            current_is_right: Value::unknown(),
        }
    }
}

/// The membership circuit for a path of fixed depth.
#[derive(Clone, Debug)]
pub struct MembershipCircuit {
    poseidon: Poseidon<Fp>,
    leaf: Value<Fp>,
    path: Vec<PathStep>,
}

impl MembershipCircuit {
    /// The circuit witnessed with a real leaf and path.
    #[must_use]
    pub fn for_witness(poseidon: &Poseidon<Fp>, leaf: Fp, proof: &MerkleProof<Fp>) -> Self {
        let path = proof
            .siblings
            .iter()
            .enumerate()
            .map(|(level, &sibling)| PathStep {
                sibling: Value::known(sibling),
                current_is_right: Value::known((proof.index >> level) & 1 == 1),
            })
            .collect();
        Self {
            poseidon: poseidon.clone(),
            leaf: Value::known(leaf),
            path,
        }
    }

    /// The circuit shape for `depth` levels, with no witness. Used for key
    /// generation.
    #[must_use]
    pub fn unknown(poseidon: &Poseidon<Fp>, depth: usize) -> Self {
        Self {
            poseidon: poseidon.clone(),
            leaf: Value::unknown(),
            path: vec![PathStep::unknown(); depth],
        }
    }
}

impl Circuit<Fp> for MembershipCircuit {
    type Config = MembershipConfig;
    type FloorPlanner = SimpleFloorPlanner;

    fn without_witnesses(&self) -> Self {
        Self::unknown(&self.poseidon, self.path.len())
    }

    fn configure(meta: &mut ConstraintSystem<Fp>) -> Self::Config {
        configure_membership(meta)
    }

    fn synthesize(
        &self,
        config: Self::Config,
        mut layouter: impl Layouter<Fp>,
    ) -> Result<(), Error> {
        let root = layouter.assign_region(
            || "merkle membership",
            |mut region| {
                let mut row = 0;
                let mut current: Option<Node> = None;
                for step in &self.path {
                    config.q_zero.enable(&mut region, row)?;
                    let zero = place(
                        &mut region,
                        config.advice[0],
                        row,
                        Value::known(Fp::ZERO),
                        None,
                    )?;
                    row += 1;

                    config.q_bits.enable(&mut region, row)?;
                    let cur = match current {
                        None => place(&mut region, config.advice[0], row, self.leaf, None)?,
                        Some(prev) => place(
                            &mut region,
                            config.advice[0],
                            row,
                            prev.value,
                            Some(prev.cell),
                        )?,
                    };
                    let sib = place(&mut region, config.advice[1], row, step.sibling, None)?;
                    let bit = place(
                        &mut region,
                        config.advice[2],
                        row,
                        step.current_is_right
                            .map(|b| if b { Fp::ONE } else { Fp::ZERO }),
                        None,
                    )?;
                    let left_value = cur
                        .value
                        .zip(sib.value)
                        .zip(bit.value)
                        .map(|((c, s), b)| c + b * (s - c));
                    let left = place(&mut region, config.advice[3], row, left_value, None)?;
                    let right = place(
                        &mut region,
                        config.advice[4],
                        row,
                        left.value
                            .zip(cur.value)
                            .zip(sib.value)
                            .map(|((l, c), s)| c + s - l),
                        None,
                    )?;
                    row += 1;

                    let out = permute(
                        &config,
                        &mut region,
                        &mut row,
                        &self.poseidon,
                        [zero, left, right],
                    )?;
                    current = Some(out[0]);
                }
                current.ok_or(Error::Synthesis)
            },
        )?;
        layouter.constrain_instance(root.cell, config.instance, 0)
    }
}

/// Proving and verifying keys for one depth.
pub struct MembershipKeys {
    params: Params<vesta::Affine>,
    pk: ProvingKey<vesta::Affine>,
    vk: VerifyingKey<vesta::Affine>,
    depth: usize,
}

impl MembershipKeys {
    /// The path depth these keys prove.
    #[must_use]
    pub const fn depth(&self) -> usize {
        self.depth
    }
}

/// Generates keys for membership proofs over trees of `depth` levels.
///
/// # Errors
/// Returns a halo2 error if key generation fails.
pub fn keygen(poseidon: &Poseidon<Fp>, depth: usize) -> Result<MembershipKeys, Error> {
    let k = required_k(poseidon, depth);
    let params = Params::<vesta::Affine>::new(k);
    let circuit = MembershipCircuit::unknown(poseidon, depth);
    let vk = keygen_vk(&params, &circuit)?;
    let pk = keygen_pk(&params, vk.clone(), &circuit)?;
    Ok(MembershipKeys {
        params,
        pk,
        vk,
        depth,
    })
}

/// Proves that `leaf` sits under `root` along `proof`.
///
/// # Errors
/// Returns an error if the path length does not match the keys' depth, or if
/// proving fails. A leaf that is not under `root` is not an error here: the
/// proof is produced and then fails to verify.
pub fn prove(
    keys: &MembershipKeys,
    poseidon: &Poseidon<Fp>,
    leaf: Fp,
    proof: &MerkleProof<Fp>,
    root: Fp,
) -> Result<Vec<u8>, Error> {
    if proof.siblings.len() != keys.depth {
        return Err(Error::Synthesis);
    }
    let circuit = MembershipCircuit::for_witness(poseidon, leaf, proof);
    let instance = [root];
    let mut transcript =
        Blake2bWrite::<_, vesta::Affine, Challenge255<vesta::Affine>>::init(Vec::new());
    create_proof(
        &keys.params,
        &keys.pk,
        &[circuit],
        &[&[&instance[..]]],
        OsRng,
        &mut transcript,
    )?;
    Ok(transcript.finalize())
}

/// `true` when `proof` shows membership under `root`. Any failure to verify,
/// including a malformed proof, returns `false`.
#[must_use]
pub fn verify(keys: &MembershipKeys, root: Fp, proof: &[u8]) -> bool {
    let instance = [root];
    let mut transcript = Blake2bRead::<_, vesta::Affine, Challenge255<vesta::Affine>>::init(proof);
    verify_proof(
        &keys.params,
        &keys.vk,
        SingleVerifier::new(&keys.params),
        &[&[&instance[..]]],
        &mut transcript,
    )
    .is_ok()
}

#[cfg(test)]
mod tests {
    use halo2_proofs::dev::MockProver;

    use super::*;
    use crate::MerkleTree;

    fn sample_tree() -> MerkleTree<Fp> {
        let leaves: Vec<Fp> = (1..=4).map(|i| Fp::from(i * 7 + 3)).collect();
        MerkleTree::new(&leaves)
    }

    #[test]
    fn every_leaf_satisfies_the_circuit() {
        let tree = sample_tree();
        let poseidon = Poseidon::<Fp>::width3();
        let k = required_k(&poseidon, tree.depth());
        for index in 0..4 {
            let proof = tree.proof(index).expect("real leaf");
            let leaf = tree.leaf(index).expect("real leaf");
            let circuit = MembershipCircuit::for_witness(&poseidon, leaf, &proof);
            MockProver::run(k, &circuit, vec![vec![tree.root()]])
                .expect("mock prover")
                .assert_satisfied();
        }
    }

    #[test]
    fn a_leaf_outside_the_tree_is_rejected() {
        let tree = sample_tree();
        let poseidon = Poseidon::<Fp>::width3();
        let k = required_k(&poseidon, tree.depth());
        let proof = tree.proof(1).expect("real leaf");
        let forged = Fp::from(999_u64);
        let circuit = MembershipCircuit::for_witness(&poseidon, forged, &proof);
        let result = MockProver::run(k, &circuit, vec![vec![tree.root()]])
            .expect("mock prover")
            .verify();
        assert!(result.is_err(), "a forged leaf must violate a constraint");
    }

    #[test]
    fn a_wrong_direction_bit_is_rejected() {
        let tree = sample_tree();
        let poseidon = Poseidon::<Fp>::width3();
        let k = required_k(&poseidon, tree.depth());
        let mut proof = tree.proof(2).expect("real leaf");
        proof.index ^= 1;
        let circuit =
            MembershipCircuit::for_witness(&poseidon, tree.leaf(2).expect("leaf"), &proof);
        let result = MockProver::run(k, &circuit, vec![vec![tree.root()]])
            .expect("mock prover")
            .verify();
        assert!(result.is_err(), "the wrong side must not hash to the root");
    }

    #[test]
    fn a_wrong_root_is_rejected() {
        let tree = sample_tree();
        let poseidon = Poseidon::<Fp>::width3();
        let k = required_k(&poseidon, tree.depth());
        let proof = tree.proof(0).expect("real leaf");
        let circuit =
            MembershipCircuit::for_witness(&poseidon, tree.leaf(0).expect("leaf"), &proof);
        let result = MockProver::run(k, &circuit, vec![vec![tree.root() + Fp::ONE]])
            .expect("mock prover")
            .verify();
        assert!(
            result.is_err(),
            "the public root must match the computed one"
        );
    }

    #[test]
    fn proof_roundtrips_and_a_forgery_does_not_verify() {
        let tree = sample_tree();
        let poseidon = Poseidon::<Fp>::width3();
        let keys = keygen(&poseidon, tree.depth()).expect("keygen");
        let proof = tree.proof(3).expect("real leaf");
        let leaf = tree.leaf(3).expect("leaf");
        let bytes = prove(&keys, &poseidon, leaf, &proof, tree.root()).expect("prove");
        assert!(verify(&keys, tree.root(), &bytes));
        assert!(!verify(&keys, tree.root() + Fp::ONE, &bytes));

        let forged =
            prove(&keys, &poseidon, Fp::from(999_u64), &proof, tree.root()).expect("prove");
        assert!(!verify(&keys, tree.root(), &forged));
        assert!(!verify(&keys, tree.root(), &[0_u8; 32]));
    }
}
