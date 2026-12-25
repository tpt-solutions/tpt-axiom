# tpt-axiom-poseidon

A field-native [Poseidon](https://eprint.iacr.org/2019/458) hash, a binary Merkle
tree over it, and a [halo2](https://crates.io/crates/halo2_proofs) circuit that
proves Merkle membership, for [`tpt-axiom`](https://github.com/tpt-solutions/tpt-axiom).

Poseidon is designed to be cheap inside a zero-knowledge circuit. Its S-box is
`x ↦ x⁵` over the field, so each round costs a handful of field multiplications
rather than a bit decomposition. This is why it is the usual choice for
commitments and Merkle trees in ZK systems.

## Features

| Item | What it is |
| --- | --- |
| `Poseidon<F>` | The permutation over any `ff::PrimeField`. `Poseidon::width3()` gives the standard width-3 instance; `Poseidon::new(width, full_rounds, partial_rounds)` builds others. |
| `Poseidon::hash2(l, r)` | Two-to-one compression, the building block of the tree. |
| `Poseidon::permute` and `permute_traced` | The raw permutation, and a traced version that records each step for circuits. |
| `MerkleTree<F>` | A binary tree of Poseidon hashes, with `root`, `leaf`, `depth`, `proof` and `poseidon`. |
| `MerkleProof<F>` | An authentication path, with `verify(poseidon, root, leaf)`. |
| `halo2` feature | `halo2::{keygen, prove, verify}`: a membership circuit over the pasta scalar field `Fp`. |

The `halo2` feature pulls in `halo2_proofs` and an RNG. Without it, the crate
depends only on `ff`.

## Native hashing and Merkle trees

Add the crate:

```toml
[dependencies]
tpt-axiom-poseidon = "0.1"
```

Build a tree and check membership:

```rust
use tpt_axiom_poseidon::{MerkleTree, Poseidon};
use halo2_proofs::pasta::Fp;

let tree = MerkleTree::new(&[Fp::from(1), Fp::from(2), Fp::from(3)]);
let proof = tree.proof(1).unwrap();
assert!(proof.verify(tree.poseidon(), tree.root(), Fp::from(2)));
```

Leaves are padded with zeros up to the next power of two. `proof(i)` returns
`None` for an index that falls in the padding, and `leaf(i)` does the same.

## Proving membership in halo2

Enable the `halo2` feature:

```toml
[dependencies]
tpt-axiom-poseidon = { version = "0.1", features = ["halo2"] }
```

Then prove that a secret leaf sits under a public root:

```rust
use tpt_axiom_poseidon::{MerkleTree, Poseidon, halo2};
use halo2_proofs::pasta::Fp;

let poseidon = Poseidon::<Fp>::width3();
let tree = MerkleTree::new(&[Fp::from(1), Fp::from(2), Fp::from(3), Fp::from(4)]);

let keys = halo2::keygen(&poseidon, tree.depth())?;           // circuit shape: depth only
let proof = tree.proof(2).unwrap();
let bytes = halo2::prove(&keys, &poseidon, tree.leaf(2).unwrap(), &proof, tree.root())?;

assert!(halo2::verify(&keys, tree.root(), &bytes));
```

The verifier needs only the keys, the public root and the proof bytes. It never
sees the leaf or the path.

### What the circuit enforces

- Each direction bit is boolean.
- The mux places the running hash on the correct side at each level, as chosen
  by the direction bit.
- The capacity element of each permutation is zero.
- The final hash equals the public root.

Each level of the path is one full Poseidon permutation, laid out as fixed-width
rows. Round constants and MDS entries sit in fixed columns, so the verifying key
commits to the hash itself. A different parameter set produces a different key
and cannot verify these proofs.

## Parameters

Round constants and the MDS matrix come from the reference procedure. It uses a
Grain-SR LFSR, self-shrinking bit selection, rejection sampling into the field,
and a Cauchy matrix `1/(xᵢ + yⱼ)`.

Width 3 (two inputs and one capacity element) uses `R_F = 8` full rounds and
`R_P = 57` partial rounds. These are circomlib's counts for BN254. They carry
margin over the minimum for a field of 254 to 255 bits.

Two details matter for interoperability:

- The MDS matrix draws its field elements by **reduction** modulo `p`, while the
  round constants use **rejection**. This split is what the reference produces.
  Using rejection for both gives a different permutation that is incompatible
  with published test vectors.
- The permutation is checked against circomlib's `poseidon(1, 2)` over BN254 in
  `tests/vectors.rs`, so the parameters match the standard ones for that field.

## Testing

```sh
cargo test -p tpt-axiom-poseidon                   # native hash, tree, vectors
cargo test -p tpt-axiom-poseidon --features halo2  # membership circuit
```

- `tests/vectors.rs` checks the permutation against circomlib's published vector.
- The `halo2` tests cover the honest round trip, and rejection of a forged leaf,
  a wrong direction bit and a wrong root.

## Security

**This crate is not audited.** The parameter procedure follows the published
reference, but the check is one published test vector, not a full
cryptanalysis of the round counts or the matrix. The membership circuit has not
been reviewed. See the workspace [SECURITY.md](../../SECURITY.md) before relying
on it for anything that matters.

The circuit does not yet constrain leaf range or index range beyond the direction
bits. The depth is fixed by the keys.

## Not yet covered

- **Not in the IR.** The membership statement is not yet exposed through
  `tpt-axiom`'s `#[zk_provable]` IR. The IR's public inputs are `i64` scalars, but
  a Poseidon output is a full field element, so the integration needs a
  field-typed public input first.
- **No parameter-generation review.** The Grain-SR procedure has not had a
  dedicated security review.

## Status

This crate is not yet published to crates.io. It is a workspace member, and the
`halo2` feature builds with the rest of the workspace.

## License

Dual-licensed under [MIT](../../LICENSE-MIT) or [Apache-2.0](../../LICENSE-APACHE), at your option.
