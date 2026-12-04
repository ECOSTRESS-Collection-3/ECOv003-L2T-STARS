//! Spatial covariance kernels, effective sample size scaling, and local process
//! innovation variance estimation for the STARS data fusion algorithm.
//!
//! # Role in the STARS Statistical Model (ATBD Section 3.4, Eq. 2a)
//! Day-to-day changes in fine-scale (70 m) NDVI or albedo are modeled as a zero-mean
//! Gaussian process:
//! $$\omega_{i,t} \sim \text{GP}\!\left(0,\, \tau_i^2,\, K(\cdot)\right)$$
//! where:
//! - $K(d) = \exp(-d / \sigma)$ is an isotropic exponential spatial correlation kernel
//!   with correlation length $\sigma$ equal to the coarse cell size (490 m for NDVI,
//!   980 m for albedo).
//! - $\tau_i^2$ is the spatially varying fine-scale innovation variance, inferred
//!   from the sample variance of temporal first-differences in the coarse VIIRS
//!   timeseries and scaled by the effective number of independent fine pixels
//!   ($N_{\text{eff}}$) within each coarse grid cell.

use rayon::prelude::*;

/// Computes the effective sample size $N_{\text{eff}}$ of independent fine-scale pixels
/// aggregated inside a single coarse grid cell of side length `agg_scale` fine pixels
/// (e.g., `agg_scale = 7` for 490 m / 70 m NDVI, `agg_scale = 14` for 980 m / 70 m albedo).
///
/// # Mathematical Formulation
/// For a block of $n = \text{agg\_scale}^2$ fine pixels with spatial correlation matrix
/// $R_{ab} = K(\|x_a - x_b\|)$, the variance of the block average $\bar{\omega}$ is
/// $\text{Var}(\bar{\omega}) = \frac{\tau^2}{n^2} \sum_{a,b} R_{ab}$. Inverting this
/// relationship yields the variance-inflation factor needed to convert coarse-cell
/// temporal variance back to single-pixel fine-scale variance:
/// $$N_{\text{eff}} = \frac{n^2}{\sum_{a=1}^n \sum_{b=1}^n R_{ab}}$$
///
/// Supports both Matérn $\nu = 3/2$ (`smoothness == 1.5`, $K(d) = (1 + d/r)e^{-d/r}$)
/// and exponential / Matérn $\nu = 1/2$ ($K(d) = e^{-d/r}$) correlation functions,
/// with a tiny diagonal nugget (`1e-16`) for numerical consistency with Julia.
pub fn compute_n_eff(agg_scale: usize, range: f64, smoothness: f64) -> f64 {
    let n = agg_scale * agg_scale;
    let mut inds = Vec::with_capacity(n);
    for i in 1..=agg_scale {
        for j in 1..=agg_scale {
            inds.push([i as f64, j as f64]);
        }
    }

    let mut total_k = 0.0f64;
    for a in 0..n {
        for b in 0..n {
            let d = (inds[a][0] - inds[b][0]).hypot(inds[a][1] - inds[b][1]);
            let mut k = if (smoothness - 1.5).abs() < 1e-12 {
                // Matérn nu = 3/2 spatial correlation kernel
                let s = d / range;
                (-s).exp() * (1.0 + s)
            } else {
                // Isotropic exponential (Matérn nu = 1/2) spatial correlation kernel
                (-d / range).exp()
            };
            if a == b {
                k += 1e-16;
            }
            total_k += k;
        }
    }
    ((n * n) as f64) / total_k
}

/// Estimates per-cell fine-scale process innovation variance $\tau^2$ in parallel
/// across a coarse timeseries cube (`shape = [nx, ny, nt]`).
///
/// Exact Rust port of Julia `fast_var_est`:
/// 1. Requires at least `min_num_obs` non-`NaN` observations in the coarse timeseries
///    for cell `(i, j)`; otherwise falls back to `default_var`.
/// 2. Computes consecutive temporal first-differences $\Delta Y_t = Y_{t+1} - Y_t$
///    across adjacent time steps (skipping pairs containing `NaN`).
/// 3. If at least 2 valid differences exist, computes their unbiased sample variance
///    $s_{\Delta}^2$ and multiplies by `n_eff_agg` ($N_{\text{eff}}$) to downscale
///    coarse-aggregate temporal variance to 70 m pixel-level innovation variance $\tau^2$.
pub fn fast_var_est(
    coarse_cov: &[f64],
    nx: usize,
    ny: usize,
    nt: usize,
    n_eff_agg: f64,
    min_num_obs: usize,
    default_var: f64,
) -> Vec<f64> {
    let mut out = vec![default_var; nx * ny];
    if nt <= 1 {
        return out;
    }

    out.par_iter_mut().enumerate().for_each(|(idx, cell_out)| {
        let i = idx / ny;
        let j = idx % ny;
        let base = (i * ny + j) * nt;

        // Count valid observations in the coarse timeseries at cell (i, j).
        let mut cnt = 0usize;
        for t in 0..nt {
            if !coarse_cov[base + t].is_nan() {
                cnt += 1;
            }
        }
        if cnt < min_num_obs {
            return;
        }

        // Collect valid consecutive day-to-day differences Y_{t+1} - Y_t.
        let mut diffs = Vec::with_capacity(nt - 1);
        for t in 0..(nt - 1) {
            let d = coarse_cov[base + t + 1] - coarse_cov[base + t];
            if !d.is_nan() {
                diffs.push(d);
            }
        }
        let nd = diffs.len();
        if nd >= 2 {
            // Unbiased sample variance of first-differences scaled to fine-pixel level via N_eff.
            let mean = diffs.iter().sum::<f64>() / (nd as f64);
            let var = diffs
                .iter()
                .map(|&v| {
                    let delta = v - mean;
                    delta * delta
                })
                .sum::<f64>()
                / ((nd - 1) as f64);
            *cell_out = var * n_eff_agg;
        }
    });

    out
}

/// Builds a symmetric `nf × nf` isotropic exponential spatial correlation matrix
/// $C_{ij} = \exp(-\|x_i - x_j\| / \sigma) + \text{reg} \cdot \delta_{ij}$ for a set
/// of 2D coordinates `coords` (ATBD Eq. 2a).
///
/// The diagonal regularization nugget `reg` guarantees strict positive definiteness
/// when candidate points are closely spaced.
pub fn exp_cor(coords: &[[f64; 2]], sigma: f64, reg: f64) -> Vec<f64> {
    let nf = coords.len();
    let mut c = vec![0.0f64; nf * nf];
    for j in 0..nf {
        c[j * nf + j] = 1.0 + reg;
        for i in (j + 1)..nf {
            let d = (coords[i][0] - coords[j][0]).hypot(coords[i][1] - coords[j][1]);
            let val = (-d / sigma).exp();
            c[i * nf + j] = val;
            c[j * nf + i] = val;
        }
    }
    c
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Verifies that `compute_n_eff` for a 7 × 7 block (490 m / 70 m) with range = 2.0
    /// and Matérn smoothness = 1.5 matches the Julia reference value (`2.002616`).
    #[test]
    fn test_compute_n_eff_matches_julia() {
        let n_eff_7 = compute_n_eff(7, 2.0, 1.5);
        assert!((n_eff_7 - 2.002616).abs() < 1e-5);
    }
}
