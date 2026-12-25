# tpt-axiom-interop

Conversion interfaces between [`tpt-axiom`](https://github.com/tpt-solutions/tpt-axiom)
and the rest of the TPT AI ecosystem.

This crate is where ecosystem coupling lives, and it is kept apart on purpose.
`tpt-axiom-core` never depends on it, so the core types carry no transitive
dependency on a sibling project or a vendor. Everything here is an adapter at
the boundary.

## Modules

| Module | Connects | What it provides |
| --- | --- | --- |
| [`augur`](src/augur.rs) | [`tpt-augur`](https://github.com/tpt-solutions/tpt-augur) | Conversions between `tpt_augur_std::Dist` and Axiom's `Fuzzy`, `Distribution`, `Uncertain` and `Bernoulli`. |
| [`inference`](src/inference.rs) | The TPT inference runtimes (`tpt-gpu`, `tpt-local-ai`, `tpt-spark`) | `InferenceSample`, the boundary type for sampled values with log-space weights. |
| [`engine`](src/engine.rs) | External AI and decision engines (LLM judges, cloud classifiers, ONNX models, rules engines) | The `DecisionEngine` trait and validated boundary types that turn raw scores into Axiom decisions. |

## `augur`: distribution conversions

`tpt-augur-std` is a real crates.io dependency, so these conversions are tested
against the genuine `Dist` type rather than a copy of it.

- `to_fuzzy_approx` converts a `Dist` to a `Fuzzy<f64>` through its exact
  closed-form moments. It is an approximation in the sense that `Fuzzy` keeps
  only a mean and a variance.
- `to_distribution` converts to a `Distribution<f64>`.
- `to_uncertain_approx` converts to an `Uncertain<f64>`.
- `to_bernoulli` converts a Bernoulli `Dist` to Axiom's `Bernoulli`.
- `from_fuzzy` and `from_distribution` go the other way. `Normal` is
  information-preserving and round-trips exactly.

Out-of-domain parameters, such as a non-positive `sigma`, are refused with a
`ConversionError::InvalidParameter` that names the distribution and the rule it
broke. A non-finite moment is refused with `ConversionError::InvalidProbability`.
Neither case is silently clamped.

## `inference`: the sample boundary

`InferenceSample` is the contract for the TPT inference runtimes. A runtime
produces a sampled value plus a log-space weight, and this type converts that
into an `Evidence<f64>` or a confidence-carrying `Score`:

```rust,ignore
use tpt_axiom_interop::inference::InferenceSample;

let sample: InferenceSample = /* produced by an inference runtime */;
let evidence = sample.to_evidence()?;   // Result<Evidence<f64>, InvalidEvidenceWeight>
let weight = sample.weight();           // the validated weight
```

The runtimes are not published to crates.io yet. This module fixes the
interface they will target. Their `From` implementations will be feature-gated
additions here, so the runtimes need no dependency on Axiom and vice versa.

## `engine`: external decision engines

Axiom itself depends on no vendor SDK, no network service and no model runtime.
An engine integration implements one trait:

- `DecisionEngine` has two associated types, `Input` and `Outcome`, and one
  required method, `classify`. `classify` performs the vendor call and returns
  an `EngineOutput`. The trait's default methods then provide `decide`
  (commit above a threshold, abstain below) and `rank` (best-first ordering).
- The integration owns all I/O. The trait performs none.

The boundary types validate and normalize what the engine returns:

| Type | Use it for |
| --- | --- |
| `EngineOutput<T>` | Scores over mutually exclusive outcomes. Accepts probabilities (`from_probabilities`) or logits (`from_logits`), with a numerically stable temperature softmax. |
| `EngineVerdict` | A single binary score (`from_probability`, `from_logit`), converted to a `Bernoulli` and decided at a threshold. |
| `MultiLabelOutput` | Independent per-label scores (`from_probabilities`). Exposes `labels`, `probability_of` and `decide`. |

Each boundary type converts to an Axiom decision type, `Decision<T>`,
`Categorical<T>`, `Ranking<T>` or `DecisionRecord<T>`, under thresholds the
caller owns. Provenance is attached, so every decision records where its scores
came from. `threshold_decision` is the free function for the common case.

Errors are reported as `EngineError`. Nothing is clamped or silently repaired.

### Why the threshold belongs to the caller

The engine returns evidence. The policy that turns evidence into an action
(what confidence is enough to act) is a product decision, so it is passed in,
not hard-coded. The same engine can therefore serve a high-stakes gate and a
low-stakes triage queue at different thresholds.

## Testing

```sh
cargo test -p tpt-axiom-interop
```

The `augur` tests run against the real `tpt-augur-std` types. The `engine` tests
exercise the boundary validation, the threshold decisions and the abstention
behaviour.

## Status

- `augur` and `engine`: implemented and tested.
- `inference`: the interface is fixed. The runtime-side `From` impls are waiting
  for those runtimes to be published.

## License

Dual-licensed under [MIT](../../LICENSE-MIT) or [Apache-2.0](../../LICENSE-APACHE), at your option.
