# tpt-axiom-macros

Procedural macros for [`tpt-axiom`](https://github.com/tpt-solutions/tpt-axiom),
currently the [`#[zk_provable]`] attribute macro.

`#[zk_provable]` analyzes an ordinary Rust function and generates:

1. the original function, unchanged — the "source of truth" Rust logic;
2. a `CircuitDefinition` implementation that lowers the function's constraints
   into a backend-agnostic `tpt_axiom_ir::ConstraintSystem`; and
3. a typed `<Fn>Inputs` struct with one field per parameter, at its declared
   Rust type, with `new(..)`, `public_names()`, `secret_names()` and `named()`.
   Functions that return a value also get `with_output(..)`.

```rust,ignore
use tpt_axiom_macros::zk_provable;

#[zk_provable(backend = "halo2")]
fn prove_balance_transfer(
    #[public] sender_balance: u64,
    #[public] receiver_balance: u64,
    #[secret] amount: u64,
) {
    assert!(sender_balance >= amount);
}

// The generated struct, for typed witnesses:
let inputs = ProveBalanceTransferInputs::new(50, 20, 30);
```

## Attribute options

- `backend = "halo2" | "arkworks" | "sp1" | "..."` — the backend the circuit
  targets. The name is validated: an empty name is an error, and a near-miss of
  a known backend gets a "did you mean" diagnostic. Custom backend names are
  still allowed.
- `register` — adds the circuit to the link-time registry from
  `tpt-axiom-zk`, so `cargo axiom check` can find it. This needs the `registry`
  feature in `tpt-axiom-zk`, and it is opt-in per function.

## Supported syntax

- Parameters annotated with `#[public]` (default) or `#[secret]`, whose types
  are integer primitives. Each parameter keeps its declared width and signedness
  in the IR.
- `let` bindings and `let mut` accumulators, with `=`, `+=`, `-=` and `*=`.
  Type ascriptions (`let x: u8 = …`) are checked against the binding they
  initialise.
- Integer arithmetic: `+`, `-`, `*`, unary `-`, and integer literals. `/` and `%`
  are supported on unsigned operands, and lower to a witnessed quotient and
  remainder.
- `assert!` with `>=`, `<=`, `>`, `<`, `==` and `!=`, and conjunctions with `&&`.
  `assert_eq!(l, r)` is also supported.
- `if` statements and `if`/`else` expressions. Both arms are lowered, and each
  arm's constraints are gated on the branch condition.
- `for i in a..b` and `for i in a..=b` over literal bounds. These are unrolled,
  capped at 1 024 iterations.
- An optional single integer `return`, which becomes a public output.

Everything else — dynamic loops, heap allocation, closures, trait objects,
function and method calls, `match`, `while` and `loop` — produces a compile-time
error with a pointer to the construct.

## Crate resolution

The macro resolves its supporting crates (`tpt-axiom-ir`, `tpt-axiom-zk`) at
expansion time via `proc-macro-crate`, falling back to the `tpt-axiom`
umbrella crate's re-exports when a caller depends on `tpt-axiom` rather than
the sub-crates directly. You shouldn't need to think about this in normal
use — it's why `use tpt_axiom::prelude::*;` alone is enough to use
`#[zk_provable]`.

## License

Dual-licensed under [MIT](../../LICENSE-MIT) or [Apache-2.0](../../LICENSE-APACHE), at your option.
