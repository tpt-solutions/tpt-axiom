//! Finite mixtures of continuous distributions.
//!
//! A mixture `Σ wᵢ Dᵢ` models a population made of sub-populations — a
//! sensor that is sometimes in a degraded mode, a prior that is one of
//! several hypotheses. [`Mixture<D>`] works for any component family that
//! implements [`ContinuousDistribution`]; [`GaussianMixture`] is the
//! common case.
//!
//! The moments are exact (law of total variance, no sampling):
//!
//! * `mean = Σ wᵢ μᵢ`
//! * `variance = Σ wᵢ (vᵢ + (μᵢ − mean)²)`
//!
//! Note that a mixture is generally *not* a [`crate::Fuzzy`] estimate:
//! converting it with `Fuzzy::new(mean, variance)` keeps the first two
//! moments and discards the multi-modality. Use the mixture itself when the
//! shape matters, and the conversion only when a single estimate is wanted.

use alloc::vec::Vec;
#[allow(unused_imports)]
use num_traits::Float as _;

use crate::families::{ContinuousDistribution, DomainError, Normal, bisect};

/// A finite mixture of component distributions with normalized weights.
#[derive(Clone, Debug, PartialEq)]
pub struct Mixture<D> {
    weights: Vec<f64>,
    components: Vec<D>,
}

/// A mixture of Gaussians.
pub type GaussianMixture = Mixture<Normal>;

impl<D: ContinuousDistribution> Mixture<D> {
    /// Builds a mixture from `(weight, component)` pairs. Weights need not
    /// sum to one: they are normalized here, so `[(2, a), (2, b)]` is the
    /// same mixture as `[(0.5, a), (0.5, b)]`.
    ///
    /// # Errors
    /// [`DomainError`] when there are no components, or a weight is
    /// non-finite or non-positive, or the weights sum to a non-finite value.
    pub fn new(parts: Vec<(f64, D)>) -> Result<Self, DomainError> {
        if parts.is_empty() {
            return Err(DomainError {
                family: "Mixture",
                reason: "needs at least one component",
            });
        }
        if parts.iter().any(|(w, _)| !w.is_finite() || *w <= 0.0) {
            return Err(DomainError {
                family: "Mixture",
                reason: "weights must be finite and positive",
            });
        }
        let total: f64 = parts.iter().map(|(w, _)| w).sum();
        if !total.is_finite() {
            return Err(DomainError {
                family: "Mixture",
                reason: "weights must sum to a finite value",
            });
        }
        let (weights, components) = parts
            .into_iter()
            .map(|(w, c)| (w / total, c))
            .unzip();
        Ok(Self {
            weights,
            components,
        })
    }

    /// The number of components.
    #[must_use]
    pub fn len(&self) -> usize {
        self.components.len()
    }

    /// `true` when there are no components (never, for a constructed mixture).
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.components.is_empty()
    }

    /// The normalized component weights, summing to one.
    #[must_use]
    pub fn weights(&self) -> &[f64] {
        &self.weights
    }

    /// The component distributions, in the order they were supplied.
    #[must_use]
    pub fn components(&self) -> &[D] {
        &self.components
    }
}

impl<D: ContinuousDistribution> ContinuousDistribution for Mixture<D> {
    fn mean(&self) -> f64 {
        self.weights
            .iter()
            .zip(&self.components)
            .map(|(w, c)| w * c.mean())
            .sum()
    }

    fn variance(&self) -> f64 {
        // Law of total variance in the centred form, which stays stable
        // when the component means are far from zero.
        let m = self.mean();
        self.weights
            .iter()
            .zip(&self.components)
            .map(|(w, c)| {
                let d = c.mean() - m;
                w * (c.variance() + d * d)
            })
            .sum()
    }

    fn pdf(&self, x: f64) -> f64 {
        self.weights
            .iter()
            .zip(&self.components)
            .map(|(w, c)| w * c.pdf(x))
            .sum()
    }

    fn cdf(&self, x: f64) -> f64 {
        self.weights
            .iter()
            .zip(&self.components)
            .map(|(w, c)| w * c.cdf(x))
            .sum()
    }

    fn quantile(&self, p: f64) -> f64 {
        assert!(p > 0.0 && p < 1.0, "quantile needs 0 < p < 1, got {p}");
        // If x is below every component's p-quantile, each component CDF is
        // below p, so the mixture CDF is too — and symmetrically above. The
        // mixture quantile therefore lies in [min qᵢ(p), max qᵢ(p)].
        let (lo, hi) = self.components.iter().fold(
            (f64::INFINITY, f64::NEG_INFINITY),
            |(lo, hi), c| {
                let q = c.quantile(p);
                (lo.min(q), hi.max(q))
            },
        );
        if lo >= hi {
            return lo;
        }
        bisect(|x| self.cdf(x), p, lo, hi)
    }

    fn prob_greater_than(&self, x: f64) -> f64 {
        // Component-wise survival keeps each far tail accurate, instead of
        // subtracting a near-one mixture CDF from one.
        self.weights
            .iter()
            .zip(&self.components)
            .map(|(w, c)| w * c.prob_greater_than(x))
            .sum()
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::float_cmp)]
    use super::*;
    use crate::families::{Gamma, kl_gaussian, kl_numeric};
    use alloc::vec;

    fn close(a: f64, b: f64, tol: f64) -> bool {
        (a - b).abs() <= tol
    }

    fn two_humps() -> GaussianMixture {
        // N(0,1) and N(4,1), equal weight: mean 2, variance 1 + 2² = 5.
        Mixture::new(vec![
            (0.5, Normal::new(0.0, 1.0).unwrap()),
            (0.5, Normal::new(4.0, 1.0).unwrap()),
        ])
        .unwrap()
    }

    #[test]
    fn moments_follow_the_law_of_total_variance() {
        let m = two_humps();
        assert!(close(m.mean(), 2.0, 1e-12));
        assert!(close(m.variance(), 5.0, 1e-12));
    }

    #[test]
    fn weights_are_normalized() {
        let m = Mixture::new(vec![
            (2.0, Normal::new(0.0, 1.0).unwrap()),
            (6.0, Normal::new(4.0, 1.0).unwrap()),
        ])
        .unwrap();
        assert_eq!(m.weights(), &[0.25, 0.75]);
        assert!(close(m.mean(), 3.0, 1e-12));
    }

    #[test]
    fn symmetric_mixture_has_median_at_the_midpoint() {
        let m = two_humps();
        assert!(close(m.cdf(2.0), 0.5, 1e-9));
        assert!(close(m.quantile(0.5), 2.0, 1e-9));
        // Quantile inverts the cdf across the bimodal gap.
        for p in [0.01, 0.2, 0.5, 0.8, 0.99] {
            assert!(close(m.cdf(m.quantile(p)), p, 1e-9), "p = {p}");
        }
    }

    #[test]
    fn pdf_integrates_to_one() {
        let m = two_humps();
        let (lo, hi, n) = (-10.0, 14.0, 20_000);
        let h = (hi - lo) / f64::from(n);
        let total: f64 = (0..=n)
            .map(|k| {
                let x = lo + h * f64::from(k);
                let w = if k == 0 || k == n {
                    0.5
                } else {
                    1.0
                };
                w * m.pdf(x)
            })
            .sum::<f64>()
            * h;
        assert!(close(total, 1.0, 1e-6), "∫pdf = {total}");
    }

    #[test]
    fn far_tail_survival_is_component_wise() {
        let m = two_humps();
        // Upper tail dominated by the N(4,1) component.
        let tail = m.prob_greater_than(10.0);
        let direct = 0.5 * Normal::new(4.0, 1.0).unwrap().prob_greater_than(10.0);
        assert!(close(tail, direct, 1e-20), "{tail} vs {direct}");
    }

    #[test]
    fn single_component_mixture_is_the_component() {
        let g = Normal::new(3.0, 2.0).unwrap();
        let m = Mixture::new(vec![(1.0, g)]).unwrap();
        assert!(close(m.mean(), 3.0, 1e-12));
        assert!(close(m.variance(), 2.0, 1e-12));
        assert!(close(m.quantile(0.9), g.quantile(0.9), 1e-9));
    }

    #[test]
    fn gamma_mixture_moments() {
        // Mixture<D> is homogeneous: one component family per mixture.
        // Gamma(2,1): mean 2, var 2. Gamma(8,1): mean 8, var 8.
        // Mean 5; variance ½(2 + 3²) + ½(8 + 3²) = 14.
        let m = Mixture::new(vec![
            (1.0, Gamma::new(2.0, 1.0).unwrap()),
            (1.0, Gamma::new(8.0, 1.0).unwrap()),
        ])
        .unwrap();
        assert!(close(m.mean(), 5.0, 1e-12));
        assert!(close(m.variance(), 14.0, 1e-12));
    }

    #[test]
    fn malformed_mixtures_are_rejected() {
        let n = || Normal::new(0.0, 1.0).unwrap();
        assert!(Mixture::<Normal>::new(vec![]).is_err());
        assert!(Mixture::new(vec![(0.0, n())]).is_err());
        assert!(Mixture::new(vec![(-1.0, n())]).is_err());
        assert!(Mixture::new(vec![(f64::NAN, n())]).is_err());
        assert!(Mixture::new(vec![(f64::MAX, n()), (f64::MAX, n())]).is_err());
    }

    #[test]
    fn general_kl_matches_the_closed_form_for_gaussians() {
        let p = Normal::new(0.0, 1.0).unwrap();
        let q = Normal::new(1.0, 2.0).unwrap();
        let exact = kl_gaussian(0.0, 1.0, 1.0, 2.0).unwrap();
        let numeric = kl_numeric(&p, &q).unwrap();
        assert!(close(numeric, exact, 1e-6), "{numeric} vs {exact}");
    }

    #[test]
    fn general_kl_against_a_mixture_is_nonnegative_and_zero_on_identity() {
        let m = two_humps();
        let g = Normal::new(2.0, 5.0).unwrap();
        let kl = kl_numeric(&m, &g).unwrap();
        assert!(kl > 0.0, "KL must be non-negative, got {kl}");
        assert!(kl_numeric(&m, &m).unwrap().abs() < 1e-12);
        // Bimodal truth against a single Gaussian with matched moments: the
        // divergence is strictly positive but finite.
        assert!(kl.is_finite());
    }

    #[test]
    fn general_kl_between_gamma_and_normal_is_finite_and_positive() {
        let gamma = Gamma::new(9.0, 3.0).unwrap();
        let normal = Normal::new(3.0, 1.0).unwrap();
        let kl = kl_numeric(&gamma, &normal).unwrap();
        assert!(kl.is_finite() && kl > 0.0, "{kl}");
    }
}
