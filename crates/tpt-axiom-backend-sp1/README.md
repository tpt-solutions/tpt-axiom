# tpt-axiom-backend-sp1

The [SP1](https://github.com/succinctlabs/sp1) adapter for
[`tpt-axiom`](https://github.com/tpt-solutions/tpt-axiom).

**Status: the `ZkBackend` contract is implemented, but proving is deferred.**
Every proving operation returns `Sp1Error::Unavailable`. This crate is not
published to crates.io (`publish = false`).

## At a glance

| Item | Current state |
| --- | --- |
| `Sp1Backend` | Implements the full `tpt_axiom_zk::ZkBackend` contract. |
| `compile` | Works. It keeps the IR as the circuit handle (`Sp1Circuit`). |
| `generate_keys`, `prove`, `verify` | Return `Sp1Error::Unavailable`, with an explanation. |
| Types `Sp1ProvingKey`, `Sp1VerifyingKey`, `Sp1Proof` | Placeholders that fix the adapter's shape. |
| Platform | The SP1 toolchain is Linux and macOS only. |

## Why it is a zkVM adapter, not a circuit adapter

SP1 is a zkVM. It does not turn the IR into a constraint system the way the
halo2 and arkworks adapters do. It executes a RISC-V program inside a zero-knowledge
virtual machine and proves that execution. A faithful adapter therefore:

1. encodes the `tpt_axiom_ir::ConstraintSystem` expression table into a compact
   form (host side);
2. builds a RISC-V guest program that interprets that table and asserts each
   constraint (guest side);
3. proves the guest program's execution with `sp1_sdk`.

The design is documented in the crate docs. The host encoder and guest
interpreter are planned as a separate `tpt-axiom-sp1-program` crate. That keeps
`sp1-sdk` out of this crate's dependency tree until the toolchain can be built
and tested.

## Why proving is deferred

The `sp1-sdk` crate and the `riscv32im-succinct-zkvm-elf` Rust target are
distributed only for Linux and macOS. The guest program cannot be built, and no
proof can be produced, on the Windows development environment where the rest
of the workspace is tested. Rather than ship a backend that compiles and then
pretends to prove, the adapter reports `Unavailable` on every proving path.

The contract is still implemented in full, so:

- dependent code compiles against `ZkBackend` today;
- a caller that tries to prove gets a clear, typed error rather than a silent
  failure;
- the adapter's shape is fixed, so the real implementation can fill it in later
  without changing callers.

## Usage

```rust,ignore
use tpt_axiom_backend_sp1::{Sp1Backend, Sp1Error};
use tpt_axiom_zk::ZkBackend;

let backend = Sp1Backend;
let ir = /* a ConstraintSystem from #[zk_provable] */;
let circuit = backend.compile(&ir)?;           // works today
match backend.generate_keys(&ir, &[]) {        // not yet available
    Err(Sp1Error::Unavailable) => { /* fall back to halo2 or arkworks */ }
    Err(Sp1Error::InvalidCircuit(reason)) => { /* the IR itself is malformed */ }
    other => { /* ... */ }
}
```

`Sp1Error` has two variants. `Unavailable` means the proving stack is not
present in this build. `InvalidCircuit` means the IR failed the same
well-formedness checks the real backends apply at compile time.

If you need a proof now, use [`tpt-axiom-backend-halo2`](../tpt-axiom-backend-halo2/README.md)
or [`tpt-axiom-backend-arkworks`](../tpt-axiom-backend-arkworks/README.md).

## Roadmap

1. Build the `tpt-axiom-sp1-program` guest interpreter for the full IR (`Expr`
   nodes, constraints and free witness variables).
2. Wire `sp1-sdk` setup, proving and verification into this adapter, behind a
   Linux CI job.
3. Add `encode_proof` and `decode_proof` so SP1 proofs travel through
   `tpt_axiom_zk::ProofEnvelope`.
4. Run the shared conformance suite from `tpt-axiom-zk` against the adapter.

## License

Dual-licensed under [MIT](../../LICENSE-MIT) or [Apache-2.0](../../LICENSE-APACHE), at your option.
