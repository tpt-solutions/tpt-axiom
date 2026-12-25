# Changelog

All notable changes to `tpt-axiom-ir` are documented here.
The format follows [Keep a Changelog](https://keepachangelog.com/en/1.1.0/),
and this crate adheres to [Semantic Versioning](https://semver.org/).

## [Unreleased]

### Added

- `IntType` (bit width + signedness) on `VariableInfo`, with
  `public_input_typed` / `secret_input_typed` / `output_typed` builders,
  `ConstraintSystem::int_type` / `expr_int_type` lookups, and the type shown
  in `describe()` (`public input x : u8`). Untyped declarations still default
  to signed `i64`, so hand-built IR is unaffected.
- Free (auxiliary) witness variables: `ConstraintSystemBuilder::free_bool`
  declares a secret, unnamed 1-bit selector. Backends range-check it, and
  `ir_digest` commits to it.
- `div_trunc`: a truncated-division node, with a quotient/remainder gadget that
  constrains `dividend == quotient·divisor + remainder`, `remainder ≥ 0` and
  `divisor − remainder − 1 ≥ 0`. A zero divisor makes the constraints fail.

### Changed

- Crate renamed from `axiom-ir` to `tpt-axiom-ir`.

## [0.1.0] - Phase 2

### Added

- `ConstraintSystemBuilder` / `Expr` / `Constraint` expression DAG.
- R1CS lowering (`r1cs.rs`) converting the IR into quadratic constraints.
- `Scalar = i64` placeholder field type.
