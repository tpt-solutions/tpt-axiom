# tpt-axiom-verify

Polynomial-identity verification for [`tpt-axiom`](https://github.com/tpt-solutions/tpt-axiom).
It checks two things that are easy to get subtly wrong:

1. that a generated ZK circuit (`tpt_axiom_ir::ConstraintSystem`, produced by
   `#[zk_provable]`) encodes the comparison its Rust source claims; and
2. that `Fuzzy<T>`'s variance-propagation formulas match their textbook identities.

The crate is `no_std`, has no external dependencies, and is a library only.

## Why polynomial identities

The expression DAG of `tpt-axiom-ir` (constants, variables, `+`, `-`, `*`, unary
`-`) and `Fuzzy<T>`'s variance formulas are both polynomials in their inputs.
Normalizing an expression into a canonical multivariate
[`poly::Polynomial`] makes equivalence checking **exact and decidable**. Two
expressions are equal as polynomials if and only if their normal forms match.

That covers the nonlinear terms that matter here. A witness product such as
`a * k` is quadratic, and a linear-arithmetic solver cannot reason about it. The
normal form handles it directly.

## Modules

| Module | Contents |
| --- | --- |
| `poly` | `Polynomial`, a canonical multivariate polynomial over `i64` coefficients, and `Mismatch`. `expect_equal` compares two polynomials and reports the difference. |
| `circuit` | `check_comparison`, `Comparison`, `normalize_all` and `evaluate`. These are the circuit checks. |
| `fuzzy` | `check_scale_variance`, `check_mul_variance` and `check_div_variance`, the variance-formula checks. |

## Checking a circuit

`normalize_all` turns every constraint in a `ConstraintSystem` into a polynomial.
`evaluate` runs the system on concrete inputs. Together they cross-check a
circuit against the Rust function it came from:

```rust,ignore
use tpt_axiom_verify::{circuit::{evaluate, normalize_all}};

let ir = ProveBalanceTransfer.build();
let normal_forms = normalize_all(&ir);      // one Polynomial per constraint

// Concrete cross-check: does the IR agree with the Rust source on this input?
let outputs = evaluate(&ir, &[("sender_balance", 50), ("receiver_balance", 20), ("amount", 30)]);
```

`check_comparison` proves that one constraint encodes the comparison it was
claimed to be (`>=`, `<=`, `>`, `<` or `==`). It catches a lowering bug such as
an off-by-one bound or swapped operands, and it works for nonlinear circuits as
well as linear ones. The `Comparison` enum names the relation being checked.

## Checking variance formulas

`fuzzy` checks the propagation rules that `tpt-axiom-core` implements:

```rust,ignore
use tpt_axiom_verify::fuzzy::{check_mul_variance, check_div_variance, check_scale_variance};

check_scale_variance()?; // Var(c·X) = c²·Var(X)
check_mul_variance()?;   // the product rule for independent operands
check_div_variance()?;   // the quotient rule
```

Each check returns `Result<(), Mismatch>`. A `Mismatch` shows the polynomial the
rule produced next to the one it expected. These checks are hand transcriptions
of the textbook identities, compared against the formulas as written. See the
module documentation for exactly what they prove. They do not verify the Rust
source of `tpt-axiom-core` automatically.

## Why not an SMT solver

An earlier draft depended on a linear-arithmetic (QF_LRA) solver from a sibling
project. That approach was dropped for two reasons:

- `tpt-axiom-ir` admits bilinear terms, and `Fuzzy`'s multiplication and division
  formulas are nonlinear. Both are outside a linear solver's reach.
- Every obligation here is a polynomial identity, not general satisfiability. A
  canonical polynomial form is strictly more capable for this domain and adds no
  dependency.

## Testing

```sh
cargo test -p tpt-axiom-verify
```

The tests cover the normal form itself, the comparison checks on linear and
nonlinear constraints, and the variance checks.

## Status

- The library is complete for the checks above.
- The `cargo axiom` CLI does not run these checks. The CLI does discover circuits
  through the `tpt-axiom-zk` registry (`cargo axiom check`), but a build-time gate
  that runs `check_comparison` over every registered circuit is not yet wired up.

## License

Dual-licensed under [MIT](../../LICENSE-MIT) or [Apache-2.0](../../LICENSE-APACHE), at your option.
