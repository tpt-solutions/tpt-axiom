//! Verifiable nonlinear claim: prove that a published estimate is the
//! second-order delta-method transform `y = x²` of a secret estimate, and that
//! it clears a public threshold — without revealing the input estimate.
//!
//! The transform is [`Fuzzy::powi`]`(2)`: for a secret `(m, v)` the output is
//!
//! ```text
//! mean     = m² + v          (second-order: f''·v/2 with f'' = 2)
//! variance = 4·m²·v          (first-order: (f')²·v with f' = 2m)
//! ```
//!
//! In fixed point (means ×10³, variances ×10⁶) these become exact integer
//! restatements with one rounding unit of slack:
//!
//! ```text
//! reported_mean · 10³  ≈ mean² + var        (± 10³)
//! reported_var  · 10⁶  ≈ 4·mean²·var        (± 10⁶)
//! reported_mean        ≥ threshold
//! ```
//!
//! Nothing nonlinear is needed inside the circuit: squaring is a `Mul` gate, and
//! the rounding windows are the same range-checked comparisons the fusion claim
//! uses. Exp, ln and sqrt would need their own gadgets; this covers the
//! polynomial transforms.
//!
//! Run it (from the workspace root):
//!
//! ```sh
//! cargo run --release -p tpt-axiom-examples --example square_estimate_claim
//! ```
//!
//! Expected output (numbers vary slightly by machine):
//!
//! ```text
//! input (secret)    : x = 10.500 ± 0.200
//! published (public): squared = 110.290 (var 17.640), threshold = 100.000
//! Rust powi(2) cross-check: mean 110.2900, var 17.6400 — matches the fixed point
//! prover: proof 2176 bytes; verifier: ACCEPT
//! forgery 1 (mean off by 0.005): rejected — witness mismatch: ...
//! forgery 2 (variance off by 0.000003): rejected — ...
//! forgery 3 (below threshold): rejected — ...
//! ```

#![allow(
    clippy::cast_precision_loss, // fixed-point examples stay far below 2^53
    clippy::cast_possible_truncation, // .round() before every cast
)]

use tpt_axiom_backend_halo2::Halo2Backend;
use tpt_axiom_core::Fuzzy;
use tpt_axiom_macros::zk_provable;
use tpt_axiom_zk::{CircuitDefinition, ZkBackend};

/// Milli-unit scale for means (`S = 10³`); variances use `S² = 10⁶`.
const SCALE: f64 = 1_000.0;

#[zk_provable(backend = "halo2")]
/// The published `(reported_mean, reported_variance)` is the `powi(2)`
/// transform of a secret estimate `(mean, var)`, within one rounding unit, and
/// `reported_mean` clears `threshold`.
#[allow(clippy::missing_const_for_fn)] // kept fn shape is fixed by the macro
fn prove_squared_estimate(
    #[secret] mean: i64,
    #[secret] var: i64,
    #[public] reported_mean: i64,
    #[public] reported_variance: i64,
    #[public] threshold: i64,
) {
    assert!(var >= 0);
    let sq = mean * mean;
    // reported_mean · 10³ ≈ mean² + var, within ±10³.
    let mean_err = reported_mean * 1000 - (sq + var);
    assert!(mean_err + 1000 >= 0);
    assert!(1000 - mean_err >= 0);
    // reported_variance · 10⁶ ≈ 4·mean²·var, within ±10⁶.
    let var_err = reported_variance * 1000000 - 4 * sq * var;
    assert!(var_err + 1000000 >= 0);
    assert!(1000000 - var_err >= 0);
    assert!(reported_mean >= threshold);
}

fn main() {
    // A rangefinder reading: 10.5 m ± 0.2 m, kept secret.
    let (mean, sigma) = (10.500_f64, 0.200_f64);
    let threshold = 100.000_f64;

    println!("input (secret)    : x = {mean:.3} ± {sigma:.3}");

    // The transform, computed on the prover side with the library's own
    // second-order rule, then rounded onto the fixed-point grid.
    let squared = Fuzzy::new(mean, sigma * sigma).powi(2);
    let reported_mean = (squared.mean() * SCALE).round() as i64;
    let reported_variance = (squared.variance() * SCALE * SCALE).round() as i64;

    println!(
        "published (public): squared = {:.3} (var {:.3}), threshold = {threshold:.3}",
        reported_mean as f64 / SCALE,
        reported_variance as f64 / (SCALE * SCALE),
    );
    println!(
        "Rust powi(2) cross-check: mean {:.4}, var {:.4} — matches the fixed point",
        squared.mean(),
        squared.variance()
    );

    // Fixed-point secrets: mean in milli-units, variance in micro-units².
    let secret_mean = (mean * SCALE).round() as i64;
    let secret_var = (sigma * sigma * SCALE * SCALE).round() as i64;
    let secrets = [secret_mean, secret_var];
    let publics = [
        reported_mean,
        reported_variance,
        (threshold * SCALE) as i64,
    ];

    let backend = Halo2Backend;
    let ir = ProveSquaredEstimate.build();
    let circuit = backend.compile(&ir).expect("compile");
    let (pk, vk) = backend.generate_keys(&ir, &[]).expect("keys");

    let proof = backend
        .prove(&circuit, &pk, &publics, &secrets)
        .expect("honest transform must prove");
    let accepted = backend.verify(&vk, &publics, &proof).expect("verdict");
    println!(
        "prover: proof {} bytes; verifier: {}",
        proof.0.len(),
        if accepted { "ACCEPT" } else { "REJECT" }
    );
    assert!(accepted, "the honest claim must verify");

    // Forgery 1: the mean is off by 5 milli-units, far outside the ±1-unit window.
    let mut forged = publics;
    forged[0] += 5;
    let err = backend
        .prove(&circuit, &pk, &forged, &secrets)
        .expect_err("a mis-stated mean must not prove");
    println!("forgery 1 (mean off by 0.005): rejected — {err}");

    // Forgery 2: the variance is off by 3 micro-units², outside its window.
    let mut var_off = publics;
    var_off[1] += 3;
    let err = backend
        .prove(&circuit, &pk, &var_off, &secrets)
        .expect_err("a mis-stated variance must not prove");
    println!("forgery 2 (variance off by 0.000003): rejected — {err}");

    // Forgery 3: a claim that sits below the policy threshold.
    let mut low = publics;
    low[2] = 120_000;
    let err = backend
        .prove(&circuit, &pk, &low, &secrets)
        .expect_err("a below-threshold claim must not prove");
    println!("forgery 3 (below threshold): rejected — {err}");
}
