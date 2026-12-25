# Changelog

All notable changes to `tpt-axiom-macros` are documented here.
The format follows [Keep a Changelog](https://keepachangelog.com/en/1.1.0/),
and this crate adheres to [Semantic Versioning](https://semver.org/).

## [Unreleased]

### Added

- Parameter and return types are carried into the IR, so backends can range
  check each named input against its own declared width and signedness
  (a `u8` input is proven in `[0, 2^8)`, not as a blanket signed `i64`).
- `let x: T = ...` type ascriptions are now enforced: a non-integer ascription
  is rejected, and one that disagrees with the declared type of the binding it
  initialises is a compile error (UI test `let_type_mismatch.rs`).
- Typed `<Fn>Inputs` struct generated for each circuit, with `new(..)`,
  `public_names()`, `secret_names()`, `named()` and, for returning circuits,
  `with_output(..)`.
- `!=` in `assert!`, as the inequality gadget (booleanity plus two gated range
  checks), and all six comparison operators as `if` conditions.
- `if` statements and `if`/`else` expressions, lowered with both arms and
  gated by a selector pinned to the condition.
- Bounded `for i in a..b` / `a..=b` loops over literal bounds, unrolled and
  capped at 1 024 iterations.
- `let mut` accumulators with `+=`, `-=` and `*=`, which rebind as fresh SSA
  values.
- `/` and `%` on unsigned operands, lowered to a witnessed quotient and
  remainder.
- The `register` option on `#[zk_provable(backend = "...")]`, which adds the
  circuit to the `tpt-axiom-zk` registry.
- `backend = "..."` validation: an empty name is an error, and a near-miss of a
  known backend gets a "did you mean" diagnostic. Custom names still work.
- Compile-error UI tests cover unsupported constructs (closures, heap
  allocation, trait objects, dynamic loop bounds, signed division, early
  returns) and unknown options.

### Changed

- Crate renamed from `axiom-macros` to `tpt-axiom-macros`.
- Crate-resolution lookups in `resolve_crate` updated for the renamed
  `tpt-axiom-ir` / `tpt-axiom-zk` package names.

### Fixed

- `lower_function` no longer fails to compile under Rust 2024: the local
  variable named `gen` (now a reserved keyword) was renamed to `lowerer`.

## [0.1.0] - Phase 2

### Added

- `#[zk_provable(backend = "...")]` attribute macro lowering straight-line
  arithmetic/assert function bodies into a generated `CircuitDefinition`.
- Support for `#[public]`/`#[secret]` parameter annotations, comparison
  assertions, `assert_eq!`, and single-expression public outputs.
