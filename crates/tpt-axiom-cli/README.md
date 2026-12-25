# tpt-axiom-cli

The [`tpt-axiom`](https://github.com/tpt-solutions/tpt-axiom) build-time
driver. It installs a `cargo-axiom` binary, so it runs as `cargo axiom`.

It inspects, checks and proves the `#[zk_provable]` circuits in your crate, and
verifies the proofs they produce. The library half (`tpt_axiom_cli::run_command`)
is what the binary calls, so the whole surface can be tested in-process.

## Commands

| Command | What it does |
| --- | --- |
| `doctor` | Report the version, the compiled-in proving backends, and the registered circuits. |
| `inspect [CIRCUIT]` | Describe a circuit's inputs and constraints. Omit the name to list all. |
| `check [CIRCUIT]` | Validate every registered circuit, as a build-time gate would. |
| `explain CIRCUIT` | Explain what a circuit asserts, constraint by constraint. |
| `keygen CIRCUIT` | Report the key-generation parameters and IR digest for a circuit. Needs a backend. |
| `prove CIRCUIT --input PATH [--out PATH]` | Prove a statement about a witness and write a `ProofEnvelope` (default `proof.json`). Needs a backend. |
| `verify CIRCUIT --proof PATH` | Verify a proof envelope against a circuit. |
| `bench CIRCUIT --input PATH [--iterations N]` | Time compile, keygen, prove and verify over N iterations (min, median, max). Halo2 only. |
| `new PATH [--template DIR] [--tpt-axiom-path PATH]` | Scaffold a project from the built-in starter or a local template. Refuses a non-empty directory. |
| `completions SHELL` | Print a completion script for bash, zsh, fish, PowerShell or elvish. |

Every command takes `--json` for machine-readable output.

Inputs are name-keyed JSON, either flat or split into `public` and `secret`
objects. They go through the same checked path as the library driver, so an
out-of-range, incomplete, misspelled or constraint-violating input is refused
before any proving work.

`verify` rebuilds the circuit's IR and checks the digest committed in the
envelope. A proof for a different circuit is a clean `false`, not an error.

## Exit codes

| Code | Meaning |
| --- | --- |
| `0` | Success. |
| `1` | A clean negative, such as a proof that did not verify. |
| `2` | A tool error, such as a bad input file or an unknown circuit. |

## Install

```sh
cargo install --path crates/tpt-axiom-cli --features halo2
```

## Proving backends are feature-gated

This crate has **no default features**. A plain build can inspect, check,
explain and scaffold, but `keygen`, `prove` and `bench` return a usage error
telling you to rebuild with a backend feature. `cargo axiom doctor` lists what
the current build has.

| Feature     | Enables                                     |
| ----------- | ------------------------------------------- |
| `halo2`     | `tpt-axiom-backend-halo2` (IPA/Vesta)       |
| `arkworks`  | `tpt-axiom-backend-arkworks` (Groth16)      |
| `full`      | both of the above                           |

The end-to-end `prove`/`keygen` tests in `tests/cli.rs` are gated on
`#[cfg(feature = "halo2")]`, so to run them:

```sh
cargo test -p tpt-axiom-cli --features halo2
```

## License

Dual-licensed under [MIT](../../LICENSE-MIT) or [Apache-2.0](../../LICENSE-APACHE), at your option.
