//! Sums and products of independent random variables.
//!
//! Three kinds of result, kept separate so the honesty of each is visible:
//!
//! * **Exact distributions** — the sum of independent Normals, Gammas with a
//!   common rate, Poissons, and Binomials with a common `p` is again a
//!   member of the same family. These return the family type.
//! * **Exact moments, non-Gaussian law** — the product of two independent
//!   Normals has exact first and second moments, but its distribution is
//!   not Normal. [`product_moments_normal`] returns the moments only; the
//!   shape is available numerically by sampling or quadrature.
//! * **Moments of any sum** — for independent summands the mean and
//!   variance add, whatever the families. [`sum_moments`] handles that, and
//!   it is exact.
//!
//! Independence is assumed throughout. For correlated inputs use
//! [`crate::Correlated`].

use crate::families::{Binomial, ContinuousDistribution, DiscreteDistribution, DomainError, Gamma, Normal, Poisson};

/// Exact mean and variance of `X + Y` for independent `X`, `Y` of any
/// families: `(μₓ + μᵧ, vₓ + vᵧ)`.
#[must_use]
pub fn sum_moments<A, B>(a: &A, b: &B) -> (f64, f64)
where
    A: ContinuousDistribution + ?Sized,
    B: ContinuousDistribution + ?Sized,
{
    (a.mean() + b.mean(), a.variance() + b.variance())
}

/// The sum of independent Normals is Normal: `N(μₐ + μ_b, vₐ + v_b)`.
///
/// # Errors
/// [`DomainError`] only if the summed variance overflows to infinity.
pub fn sum_normal(a: &Normal, b: &Normal) -> Result<Normal, DomainError> {
    Normal::new(a.mu() + b.mu(), a.sigma2() + b.sigma2())
}

/// Exact first two moments of `X · Y` for independent Normals:
/// `E[XY] = μₐμ_b` and `Var(XY) = vₐv_b + vₐμ_b² + v_bμₐ²`.
///
/// The product is **not** Normal (its distribution is a Bessel-type mixture
/// of the same flavour as the product of two standard Normals), so these
/// are moments only. The variance is written in the expanded form
/// `(μₐ² + vₐ)(μ_b² + v_b) − μₐ²μ_b²`, which avoids the cancellation a
/// direct subtraction would suffer for small variances.
#[must_use]
pub fn product_moments_normal(a: &Normal, b: &Normal) -> (f64, f64) {
    let (ma, va, mb, vb) = (a.mu(), a.sigma2(), b.mu(), b.sigma2());
    (ma * mb, va * vb + va * mb * mb + vb * ma * ma)
}

/// The sum of independent Gammas with a common rate is Gamma with the
/// shapes added: `Gamma(kₐ + k_b, λ)`.
///
/// # Errors
/// [`DomainError`] when the rates differ (beyond a `1e-12` relative
/// tolerance) — then the sum has no closed form in this family.
pub fn sum_gamma(a: &Gamma, b: &Gamma) -> Result<Gamma, DomainError> {
    if (a.rate() - b.rate()).abs() > 1e-12 * a.rate().max(b.rate()) {
        return Err(DomainError {
            family: "sum_gamma",
            reason: "closed-form sum needs a common rate",
        });
    }
    Gamma::new(a.shape() + b.shape(), a.rate())
}

/// The sum of independent Poissons is Poisson with the rates added.
///
/// # Errors
/// [`DomainError`] only if the summed rate overflows to infinity.
pub fn sum_poisson(a: &Poisson, b: &Poisson) -> Result<Poisson, DomainError> {
    Poisson::new(a.rate() + b.rate())
}

/// The sum of independent Binomials with a common success chance is
/// Binomial with the trial counts added: `Bin(nₐ + n_b, p)`.
///
/// # Errors
/// [`DomainError`] when the chances differ (beyond `1e-12`), or the trial
/// count overflows `u64`.
pub fn sum_binomial(a: &Binomial, b: &Binomial) -> Result<Binomial, DomainError> {
    if (a.p() - b.p()).abs() > 1e-12 {
        return Err(DomainError {
            family: "sum_binomial",
            reason: "closed-form sum needs a common success chance",
        });
    }
    let n = a.n().checked_add(b.n()).ok_or(DomainError {
        family: "sum_binomial",
        reason: "trial count overflows u64",
    })?;
    Binomial::new(n, a.p())
}

/// Convenience: the pmf of a Poisson sum is the discrete convolution of the
/// pmfs — exposed so the closed form can be checked against it.
#[must_use]
pub fn convolve_pmf<A, B>(a: &A, b: &B, k: u64) -> f64
where
    A: DiscreteDistribution + ?Sized,
    B: DiscreteDistribution + ?Sized,
{
    (0..=k).map(|j| a.pmf(j) * b.pmf(k - j)).sum()
}

#[cfg(test)]
mod tests {
    #![allow(clippy::float_cmp)]
    use super::*;
    use crate::Fuzzy;

    fn close(a: f64, b: f64, tol: f64) -> bool {
        (a - b).abs() <= tol
    }

    #[test]
    fn sum_of_normals_is_the_normal_of_summed_moments() {
        let a = Normal::new(1.0, 2.0).unwrap();
        let b = Normal::new(-3.0, 0.5).unwrap();
        let s = sum_normal(&a, &b).unwrap();
        assert_eq!(s.mu(), -2.0);
        assert_eq!(s.sigma2(), 2.5);
        let (m, v) = sum_moments(&a, &b);
        assert_eq!((m, v), (s.mu(), s.sigma2()));
    }

    #[test]
    fn sum_of_normals_has_the_right_cdf() {
        // Monte Carlo-free check: the closed-form sum's cdf matches the
        // convolution of the pdfs at a point, by trapezoid quadrature.
        let a = Normal::new(0.0, 1.0).unwrap();
        let b = Normal::new(1.0, 1.0).unwrap();
        let s = sum_normal(&a, &b).unwrap();
        let x = 0.7;
        // P(A + B ≤ x) = ∫ pdf_a(t) cdf_b(x − t) dt
        let (lo, hi, n) = (-12.0, 12.0, 24_000);
        let h = (hi - lo) / f64::from(n);
        let mut acc = 0.0;
        for k in 0..=n {
            let t = lo + h * f64::from(k);
            let w = if k == 0 || k == n { 0.5 } else { 1.0 };
            acc += w * a.pdf(t) * b.cdf(x - t);
        }
        acc *= h;
        assert!(close(s.cdf(x), acc, 1e-6), "{} vs {acc}", s.cdf(x));
    }

    #[test]
    fn product_moments_match_the_fuzzy_mul_variance() {
        // Fuzzy's independent multiplication uses the same expansion.
        let a = Normal::new(2.0, 0.25).unwrap();
        let b = Normal::new(5.0, 0.04).unwrap();
        let (m, v) = product_moments_normal(&a, &b);
        let f = Fuzzy::new(2.0, 0.25) * Fuzzy::new(5.0, 0.04);
        assert!(close(m, f.mean(), 1e-12));
        assert!(close(v, f.variance(), 1e-12), "{v} vs {}", f.variance());
    }

    #[test]
    fn product_variance_matches_the_expanded_form() {
        let a = Normal::new(0.3, 1e-6).unwrap();
        let b = Normal::new(0.2, 1e-6).unwrap();
        let (_, v) = product_moments_normal(&a, &b);
        let expanded = (0.3_f64.powi(2) + 1e-6) * (0.2_f64.powi(2) + 1e-6) - 0.3_f64.powi(2) * 0.2_f64.powi(2);
        assert!(close(v, expanded, 1e-15), "{v} vs {expanded}");
    }

    #[test]
    fn gamma_sum_needs_a_common_rate_and_adds_shapes() {
        let a = Gamma::new(2.0, 3.0).unwrap();
        let b = Gamma::new(5.0, 3.0).unwrap();
        let s = sum_gamma(&a, &b).unwrap();
        assert_eq!(s.shape(), 7.0);
        assert_eq!(s.rate(), 3.0);
        assert!(sum_gamma(&a, &Gamma::new(5.0, 1.0).unwrap()).is_err());
    }

    #[test]
    fn poisson_sum_adds_rates_and_matches_the_convolution() {
        let a = Poisson::new(1.5).unwrap();
        let b = Poisson::new(2.5).unwrap();
        let s = sum_poisson(&a, &b).unwrap();
        assert_eq!(s.rate(), 4.0);
        for k in 0..12 {
            assert!(
                close(convolve_pmf(&a, &b, k), s.pmf(k), 1e-12),
                "k = {k}"
            );
        }
    }

    #[test]
    fn binomial_sum_adds_trials_and_matches_the_convolution() {
        let a = Binomial::new(3, 0.4).unwrap();
        let b = Binomial::new(4, 0.4).unwrap();
        let s = sum_binomial(&a, &b).unwrap();
        assert_eq!(s.n(), 7);
        for k in 0..=7 {
            assert!(
                close(convolve_pmf(&a, &b, k), s.pmf(k), 1e-12),
                "k = {k}"
            );
        }
        assert!(sum_binomial(&a, &Binomial::new(4, 0.5).unwrap()).is_err());
    }
}
