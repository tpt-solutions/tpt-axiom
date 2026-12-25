# tpt-axiom-ir

The shared arithmetic intermediate representation (IR) for
[`tpt-axiom`](https://github.com/tpt-solutions/tpt-axiom). It is `no_std` and
backend-agnostic.

The IR sits between the Rust source of a circuit and any zero-knowledge backend.
`#[zk_provable]` lowers an annotated Rust function into a `ConstraintSystem`.
The backends (`tpt-axiom-backend-halo2`, `tpt-axiom-backend-arkworks`,
`tpt-axiom-backend-sp1`) then compile that system into their own proving stacks.
Because every backend reads the same IR, a circuit has one definition and one
digest, whichever backend proves it.

You rarely use this crate directly. Depend on the `tpt-axiom` umbrella crate
unless you are writing a backend, a tool that inspects circuits, or a test that
builds IR by hand.

## Concepts

### Expressions (`Expr`)

A circuit is a directed acyclic graph of expression nodes. Each node is referred
to by an `ExprId`:

| Node | Meaning |
| --- | --- |
| `Const(Scalar)` | A constant. `Scalar` is `i64`. |
| `Var(index)` | A named variable, indexed into the system's variable table. |
| `Add(l, r)`, `Sub(l, r)`, `Mul(l, r)` | Field arithmetic, which is exact integer arithmetic under the faithfulness rule below. |
| `Neg(e)` | Unary negation. |
| `Div(dividend, divisor)` | Truncated integer division, from `div_trunc`. Its quotient and remainder are constrained by a gadget. |

### Variables

Each named variable has a `Visibility`, either `Public` (known to the verifier)
or `Secret` (known only to the prover). A circuit's output is a public value it
computes.

Free (auxiliary) variables are a separate kind. They are secret and unnamed, so
the caller never supplies them. The prover solves them, for example a selector
bit, and the verifier never sees them.

Each variable also has an `IntType` (a bit width and a signedness). An input
declared `u8` is range-checked to `[0, 2^8)`. Untyped declarations default to
signed `i64`, so hand-built IR stays simple.

```rust
use tpt_axiom_ir::{IntType, ConstraintSystemBuilder};

let mut b = ConstraintSystemBuilder::new("prove_age_over");
let age = b.secret_input_typed("age", IntType::U8);
let threshold = b.public_input_typed("threshold", IntType::U8);
let margin = b.sub(age, threshold);
b.constrain_non_negative(margin);
let ir = b.build();
```

### Constraints (`Constraint`)

Three kinds of constraint cover every circuit:

| Constraint | Meaning |
| --- | --- |
| `Zero(e)` | `e == 0` |
| `Equal(l, r)` | `l == r` |
| `NonNegative(e)` | `e ≥ 0` |

Comparison operators are built from these. `a ≥ b` becomes `NonNegative(a − b)`,
and `a != b` becomes the inequality gadget, which uses a free selector. The
macro does this lowering. The builder exposes the primitives it needs.

### Gadgets

Some operations are not single constraints. The builder provides them as
gadgets:

- `div_trunc` and `constrain_division` witness a quotient and remainder, then
  constrain `dividend == quotient·divisor + remainder`, `remainder ≥ 0` and
  `divisor − remainder − 1 ≥ 0`. A zero divisor makes the constraints fail.
- `free_bool` declares a 1-bit free selector. Backends range-check it like any
  input, so a selector outside `{0, 1}` cannot prove anything.

## Faithfulness and validation

The IR's scalar is `i64`, but backends compute over prime fields of about 254
bits. For field arithmetic to match integer arithmetic, no intermediate value
may be able to wrap the field modulus.

`ConstraintSystem::validate` rejects any circuit whose intermediate values are
statically bounded at or above `MAX_FAITHFUL_BITS` (250 bits). Every real backend
calls it at compile time. A circuit that passes validation has integer semantics
in every backend.

## Lowering to R1CS

`lower_r1cs(&ir)` turns a `ConstraintSystem` into an `R1CS`, a list of quadratic
gates over a flat witness vector. The arkworks backend uses this form directly.
The `R1CS::evaluate` method checks a witness against it:

```rust
use tpt_axiom_ir::{lower_r1cs};

let r1cs = lower_r1cs(&ir)?;
r1cs.evaluate(&witness)?;   // Err(EvaluationError) names the violated gate
```

`evaluate_linear` evaluates a single linear combination, for callers that need
one gate at a time.

## Inspecting a circuit

`describe()` returns a human-readable listing of a system's variables, their
types and visibility, and its constraints. `cargo axiom inspect` gives the
circuit's inputs and constraints from the same IR.

```rust
println!("{}", ir.describe());
// public input threshold : u8
// secret input age : u8
// ...
```

Useful accessors:

| Method | Returns |
| --- | --- |
| `num_public()` / `num_secret()` | The number of named public and secret inputs. |
| `num_free()` / `free_variables()` | The number of free variables, and their indices. |
| `variable_id(name)` | The index of a named variable. |
| `int_type(variable)` / `expr_int_type(expr)` | The declared integer type. |
| `validate()` | `Ok(())`, or a `CircuitError` describing the first problem. |

## What is not here

- **Prime-field values.** The IR models integers. Field encoding happens in each
  backend (`encode_scalar` in the halo2 and arkworks crates).
- **Field-typed public inputs.** A public input is an `i64`. A hash output is a
  field element, so Poseidon membership is not yet expressible in the IR. See
  `tpt-axiom-poseidon`.
- **Nonlinear gadgets** such as `exp`, `ln` and `sqrt`.

## Testing

```sh
cargo test -p tpt-axiom-ir
```

The tests cover construction, validation, the R1CS lowering and evaluation, and
the typed-input rules.

## License

Dual-licensed under [MIT](../../LICENSE-MIT) or [Apache-2.0](../../LICENSE-APACHE), at your option.
