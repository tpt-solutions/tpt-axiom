# tpt-axiom-core

Probabilistic and uncertainty types for [`tpt-axiom`](https://github.com/tpt-solutions/tpt-axiom) — `no_std`, dependency-light, and usable on its own.

The crate has four layers:

- **Measurements:** [`Fuzzy<T>`], a value paired with a variance that propagates
  automatically through ordinary arithmetic, and [`Distribution<T>`], a general
  wrapper (Gaussian and constant cases).
- **Distribution families:** `Normal`, `Uniform`, `Beta`, `Gamma`, `LogNormal`,
  `StudentT`, `Poisson` and `Binomial`, plus `Mixture<D>` and `GaussianMixture`.
- **Correlated uncertainty:** `Correlated`, a mean vector with a full covariance
  matrix that propagates exactly under linear maps.
- **Decisions and AI workloads:** the `intelligence` types (`Probability`,
  `Confidence`, `Decision<T>`, `Evidence<T>`, …), decision records, and the
  `logits` helpers.

## `Fuzzy<T>`

Every `+`, `-`, `*`, `/` on a `Fuzzy<T>` produces a new `Fuzzy<T>` whose mean
and variance are derived from the first-order (Gaussian) error-propagation
rules — the same formulas you'd use by hand for sensor fusion, Kalman filters,
or quantitative error analysis, but expressed as ordinary Rust arithmetic:

```rust
use tpt_axiom_core::Fuzzy;

let pos: Fuzzy<f64> = Fuzzy::new(10.5, 0.5); // mean 10.5, variance 0.5
let vel: Fuzzy<f64> = Fuzzy::new(2.0, 0.1);
let dt = 0.2_f64;

let next_pos = pos + vel * dt; // uncertainty propagates automatically
assert!((next_pos.mean() - 10.9).abs() < 1e-9);
```

`Fuzzy<T>` also supports:

- `fuse` and `fuse_all` — minimum-variance combination of independent
  estimates (a one-shot Kalman update), with a checked variant.
- `transform(f, f', f'')` — a generic nonlinear engine with second-order mean
  correction, and the closed-form `exp`, `ln`, `sqrt`, `powi` and `tanh` built
  on it. Out-of-domain inputs follow IEEE semantics instead of panicking.
- `confidence_interval`, `z_score` and `one_sigma`.

Independence is assumed. When inputs are correlated, use `Correlated` below,
because `Fuzzy` arithmetic reports `x − x` as `2v`.

## `Distribution<T>`

`Distribution<T>` is a coarser-grained probabilistic wrapper with `Gaussian`
and `Constant` variants, arithmetic operators that delegate to `Fuzzy<T>`'s
propagation rules, and a `sample` method that takes an injected uniform
generator.

## Distribution families

The `families` module implements `ContinuousDistribution` (and
`DiscreteDistribution` for the counting families). Each family provides
`mean`, `variance`, `pdf`/`pmf`, `cdf`, `quantile` (bracket-widening
bisection) and `prob_greater_than`.

- Conjugate updates: `Beta::update_bernoulli` and `Gamma::update_poisson`.
- Divergence: `kl_gaussian` (closed form) and `kl_numeric` (composite Simpson,
  for any two `ContinuousDistribution`s).
- `Mixture<D>` takes normalized weights and computes the mean and the
  law-of-total-variance variance. `GaussianMixture` is the common case.
- `combine` gives closed forms for sums (Normal, Gamma with equal rate, Poisson,
  Binomial with equal `p`), products of Normals, and `convolve_pmf` for the
  rest.

The `special` module provides the dependency-free `lgamma`, `gamma_p`/`gamma_q`
and `beta_reg` that these use, accurate to about 1e-14 in their domains.

## Correlated uncertainty

`Correlated` carries a mean vector and a validated covariance matrix (finite,
symmetric, positive semi-definite, checked by Cholesky). It is built with
`independent`, with `pair` for two correlated values, or with `CorrelatedBuilder`
for the general N-variable case (`estimate`, `correlate`, `build`).

Propagation is exact for linear maps: `weighted_sum` (`wᵀΣw`) and `linear_map`
(`AΣAᵀ`). For nonlinear maps, `nonlinear_map` and `delta_scalar` apply the
first-order delta method with a Jacobian or gradient, and
`delta_scalar_second_order` adds a Hessian mean correction.

## Sampling and Monte Carlo

The `propagate` module offers two ways to push uncertainty through an arbitrary
function of two `Fuzzy` values: `unscented` (five deterministic sigma points)
and `monte_carlo` (Welford-accumulated sampling against an injected generator).

## Decisions and AI workloads

- `intelligence`: `Probability` (validated `[0, 1]`), `Confidence` (a distinct
  type, with explicit conversions), `Bernoulli`, `Categorical<T>`, `Uncertain<T>`,
  `Score<T>`, `Decision<T>` (abstention is a first-class outcome), `Evidence<T>`
  and `Provenance`. Opt-in `serde` support covers them and `Fuzzy<T>`.
- `decision_types`: `Ranking<T>`, `MultiLabelDecision`, `Hypotheses<T>`,
  `DecisionRecord<T>` and `Calibration`.
- `logits`: temperature-scaled, max-subtracted `softmax` and `log_softmax`,
  `cross_entropy` and `top_k`.

## Feature status

- `Fuzzy<T>` arithmetic, nonlinear transforms, and fusion: implemented and tested.
- Distribution families, mixtures, `combine` and `kl_numeric`: implemented and
  tested against closed forms and direct sums.
- `Correlated`, including nonlinear delta-method maps: implemented and tested.
- `stats` (`erf`, `erfc`, `norm_cdf`, `norm_ppf`): accurate to about 1e-15
  relative error, including the far tail.

Correlated inputs must be declared through `Correlated`. `Fuzzy` treats its
operands as independent, so it will not detect correlation for you.

## License

Dual-licensed under [MIT](../../LICENSE-MIT) or [Apache-2.0](../../LICENSE-APACHE), at your option.
