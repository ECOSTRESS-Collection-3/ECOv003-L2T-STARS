//! Parallel block-wise Kalman filter solver for the STARS multi-sensor data fusion
//! algorithm.
//!
//! # Algorithm Overview (ATBD Sections 3.4–3.5)
//! STARS fuses high spatial resolution observations (HLS, 70 m target grid) with high
//! temporal resolution coarse observations (VIIRS, 490 m for NDVI / 980 m for albedo)
//! using a moving-window state-space Kalman filter:
//!
//! - **Augmented state vector** ($z_t = [x_t^T, b_t^T]^T \in \mathbb{R}^{n_f + n_b}$):
//!   combines $n_f$ fine-scale 70 m pixel states $x_t$ (target core pixels, buffered
//!   neighbors, and Sobol quasi-Monte Carlo background samples) with $n_b$ dynamic
//!   coarse-sensor bias states $b_t$ centered on the target coarse cell $(k, l)$.
//! - **State evolution (predict step)**:
//!   - Fine-scale pixels follow a first-order autoregressive / Markov process
//!     $x_t = \phi x_{t-1} + \omega_t$, where $\omega_t \sim \mathcal{N}(0, W_x)$ has
//!     isotropic exponential spatial correlation $K(d) = \exp(-d / \sigma)$ scaled by
//!     local day-to-day variability $\tau_i$ (`cov_scale`).
//!   - Coarse-sensor bias states evolve as a random walk $b_t = b_{t-1} + \eta_t$ with
//!     diagonal innovation variance $\sigma_b^2 = 10^{-6}$, reconciling systematic
//!     radiometric offsets between VIIRS and HLS without static pre-calibration.
//! - **Observation model (update step)**:
//!   - Fine HLS observations directly measure individual 70 m pixels ($H_f x_t$).
//!   - Coarse VIIRS observations measure the spatial mean over all 70 m pixels $A_j$
//!     within coarse cell $j$ plus that cell's dynamic bias state:
//!     $Y_{j,t}^c = \frac{1}{|A_j|} \sum_{i \in A_j} x_{i,t} + b_{j,t} + \epsilon_{j,t}^c$.
//! - **Block-wise parallel execution**: Each coarse cell $(k, l)$ in the MGRS tile is
//!   solved independently across a `rayon` thread pool, keeping matrix inversions
//!   ($O(m^3)$ via `faer` Cholesky / LU) small and cache-local while retaining only
//!   the posterior mean and standard deviation for the central coarse cell's pixels.

use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Instant;

use faer::linalg::matmul::matmul;
use faer::prelude::*;
use faer::{Mat, Parallelism};
use indicatif::{ProgressBar, ProgressStyle};
use ndarray::{Array2, ArrayView2, ArrayView3};
use rayon::prelude::*;

use crate::sobol::sobol_bau_ij;
use crate::spatial::{
    bbox_from_centroid, find_all_ij_ext, find_overlapping_ext, get_sij_from_ij, merge_extents,
};

/// Input rasters, grid metadata, prior states, and covariance hyperparameters for
/// running STARS Kalman filter fusion across a single MGRS tile.
pub struct FusionInputs<'a> {
    /// Coarse-resolution VIIRS timeseries cube `(nx_c, ny_c, nt_c)` (490 m NDVI or 980 m albedo).
    pub coarse_data: ArrayView3<'a, f64>,
    /// 1-based assimilation day indices `[1..=n_times]` corresponding to each slice in `coarse_data`.
    pub coarse_dates: &'a [usize],
    /// Fine-resolution HLS timeseries cube `(nx_f, ny_f, nt_f)` resampled to the 70 m MGRS grid.
    pub fine_data: ArrayView3<'a, f64>,
    /// 1-based assimilation day indices `[1..=n_times]` corresponding to each slice in `fine_data`.
    pub fine_dates: &'a [usize],
    /// Center coordinate `[x, y]` of coarse grid cell `(1, 1)` in tile CRS.
    pub coarse_origin: [f64; 2],
    /// Signed coarse pixel spacing `[dx, dy]` in meters (e.g., `[490.0, -490.0]`).
    pub coarse_csize: [f64; 2],
    /// Center coordinate `[x, y]` of fine 70 m grid cell `(1, 1)` in tile CRS.
    pub fine_origin: [f64; 2],
    /// Signed fine pixel spacing `[dx, dy]` in meters (`[70.0, -70.0]`).
    pub fine_csize: [f64; 2],
    /// Prior fine-scale posterior mean `(nx_f, ny_f)` at $t = 0$.
    pub prior_mean: ArrayView2<'a, f64>,
    /// Prior fine-scale posterior variance `(nx_f, ny_f)` at $t = 0$.
    pub prior_var: ArrayView2<'a, f64>,
    /// Prior coarse-sensor bias mean `(nx_c, ny_c)` at $t = 0$.
    pub prior_bias_mean: ArrayView2<'a, f64>,
    /// Prior coarse-sensor bias variance `(nx_c, ny_c)` at $t = 0$.
    pub prior_bias_var: ArrayView2<'a, f64>,
    /// Spatially varying day-to-day process innovation scale $\tau_i$ `(nx_f, ny_f)` (`model_pars[:, :, 1]`).
    pub cov_scale: ArrayView2<'a, f64>,
    /// Spatial correlation range $\sigma$ (in meters, equal to coarse cell size) for the exponential GP kernel.
    pub coarse_cell_size: f64,
    /// Total number of daily assimilation steps in the trailing window (typically 7 days).
    pub n_times: usize,
    /// Maximum number of 2D Sobol quasi-Monte Carlo background BAUs sampled per window.
    pub nsamp: usize,
    /// Spatial buffer radius around the target coarse cell, expressed in fine pixel units.
    pub window_buffer: f64,
    /// Covariance weighting factor.
    pub cov_wt: f64,
    /// Spatial range scaling parameter $\phi$.
    pub phi: f64,
    /// First-order autoregressive state transition coefficient (`1.0` for random-walk state evolution).
    pub ar_par: f64,
    /// Number of surrounding coarse-cell rings included in the moving window extent.
    pub nb_coarse: f64,
}

/// Fused posterior state estimates assembled across the full MGRS tile on the final target day.
pub struct FusionOutputs {
    /// Posterior mean NDVI or albedo `(nx_f, ny_f)` on the 70 m target grid.
    pub fused_mean: Array2<f64>,
    /// Posterior 1-sigma uncertainty (standard deviation) `(nx_f, ny_f)` at 70 m.
    pub fused_sd: Array2<f64>,
    /// Posterior dynamic coarse-sensor bias mean `(nx_c, ny_c)` at 490 m / 980 m.
    pub fused_bias: Array2<f64>,
    /// Posterior coarse-sensor bias variance/uncertainty `(nx_c, ny_c)` at 490 m / 980 m.
    pub fused_bias_sd: Array2<f64>,
}

/// Executes block-wise STARS Kalman filter data fusion in parallel over all coarse grid cells.
///
/// Exact Rust port of Julia `coarse_fine_scene_fusion_cbias_pmap` + `coarse_fine_fusion_cbias_dict`:
/// 1. Partitions the tile into `nx_c × ny_c` moving windows, one centered on each coarse cell `(k, l)`.
/// 2. Solves each window's local state-space Kalman filter in parallel via [`solve_window`] on a
///    `rayon` thread pool of `num_workers` threads.
/// 3. Scatters each window's core target pixels (`7 × 7` for NDVI, `14 × 14` for albedo) and central
///    coarse bias state into the output tile arrays.
pub fn run_scene_fusion(inp: &FusionInputs<'_>, num_workers: usize) -> FusionOutputs {
    let t_total = Instant::now();
    let window_csize = inp.coarse_csize;
    let target_csize = inp.fine_csize;
    let window_origin = inp.coarse_origin;
    let target_origin = inp.fine_origin;

    let window_ndims = [inp.coarse_data.shape()[0], inp.coarse_data.shape()[1]];
    let target_ndims = [inp.fine_data.shape()[0], inp.fine_data.shape()[1]];

    // Enumerate 1-based coarse cell coordinates (k, l) covering the entire MGRS tile.
    let n_win = window_ndims[0] * window_ndims[1];
    let mut win_indices = Vec::with_capacity(n_win);
    for k in 1..=window_ndims[0] {
        for l in 1..=window_ndims[1] {
            win_indices.push((k, l));
        }
    }

    let sgn_target = [
        if target_csize[0] >= 0.0 { 1.0 } else { -1.0 },
        if target_csize[1] >= 0.0 { 1.0 } else { -1.0 },
    ];
    let abs_fine_csize = [target_csize[0].abs(), target_csize[1].abs()];
    let abs_coarse_csize = [window_csize[0].abs(), window_csize[1].abs()];

    let t_pool = Instant::now();
    let pool = rayon::ThreadPoolBuilder::new()
        .num_threads(num_workers.max(1))
        .build()
        .expect("failed to build rayon thread pool");
    let pool_init_sec = t_pool.elapsed().as_secs_f64();

    let pb = ProgressBar::new(n_win as u64);
    pb.set_style(
        ProgressStyle::with_template(
            "{spinner:.green} [{elapsed_precise}] [{bar:36.cyan/blue}] {pos}/{len} windows ({per_sec}, ETA {eta})",
        )
        .unwrap()
        .progress_chars("█▉▊▋▌▍▎▏ "),
    );
    let completed = AtomicUsize::new(0);

    // Solve all coarse-cell moving windows concurrently.
    let t_solve = Instant::now();
    let results: Vec<WindowResult> = pool.install(|| {
        win_indices
            .par_iter()
            .map(|&(k, l)| {
                let res = solve_window(
                    inp,
                    k,
                    l,
                    window_origin,
                    window_csize,
                    window_ndims,
                    target_origin,
                    target_csize,
                    target_ndims,
                    sgn_target,
                    abs_fine_csize,
                    abs_coarse_csize,
                );
                let prev = completed.fetch_add(1, Ordering::Relaxed) + 1;
                if prev & 63 == 0 || prev == n_win {
                    pb.set_position(prev as u64);
                }
                res
            })
            .collect()
    });
    let solve_sec = t_solve.elapsed().as_secs_f64();
    pb.finish_and_clear();

    // Stitch non-overlapping core predictions from every window into the tile-wide output grids.
    let t_assemble = Instant::now();
    let mut fused_mean = Array2::<f64>::zeros((target_ndims[0], target_ndims[1]));
    let mut fused_sd = Array2::<f64>::zeros((target_ndims[0], target_ndims[1]));
    let mut fused_bias = Array2::<f64>::zeros((window_ndims[0], window_ndims[1]));
    let mut fused_bias_sd = Array2::<f64>::zeros((window_ndims[0], window_ndims[1]));

    for res in results {
        fused_bias[[res.bias_ij[0] - 1, res.bias_ij[1] - 1]] = res.bias_mean;
        fused_bias_sd[[res.bias_ij[0] - 1, res.bias_ij[1] - 1]] = res.bias_sd;
        for (idx, &[ti, tj]) in res.target_ij.iter().enumerate() {
            fused_mean[[ti - 1, tj - 1]] = res.target_mean[idx];
            fused_sd[[ti - 1, tj - 1]] = res.target_sd[idx];
        }
    }
    let assemble_sec = t_assemble.elapsed().as_secs_f64();
    let total_sec = t_total.elapsed().as_secs_f64();
    let win_per_sec = if solve_sec > 0.0 {
        (n_win as f64) / solve_sec
    } else {
        0.0
    };

    eprintln!(
        "[Rust] kernel timing breakdown: pool_init={:.3}s, kalman_solve={:.2}s ({:.1} windows/s), assemble={:.3}s, kernel_total={:.2}s",
        pool_init_sec, solve_sec, win_per_sec, assemble_sec, total_sec
    );

    FusionOutputs {
        fused_mean,
        fused_sd,
        fused_bias,
        fused_bias_sd,
    }
}

/// Posterior state summary extracted from a single moving-window Kalman filter run.
struct WindowResult {
    /// 1-based `[i, j]` coordinates of the core 70 m pixels inside coarse cell `(k, l)`.
    target_ij: Vec<[usize; 2]>,
    /// 1-based `[k, l]` coordinate of the central coarse cell.
    bias_ij: [usize; 2],
    /// Posterior mean $m_T$ for each pixel in `target_ij`.
    target_mean: Vec<f64>,
    /// Posterior standard deviation $\sqrt{\text{diag}(C_T)}$ for each pixel in `target_ij`.
    target_sd: Vec<f64>,
    /// Posterior bias mean $b_{j, T}$ for the central coarse cell `(k, l)`.
    bias_mean: f64,
    /// Posterior bias variance for the central coarse cell `(k, l)`.
    bias_sd: f64,
}

/// Builds and solves the local state-space Kalman filter for coarse cell `(k, l)`.
///
/// # Window Construction
/// 1. **Core target pixels (`target_ij`)**: All 70 m pixels strictly inside coarse cell `(k, l)`
///    ($49$ pixels for NDVI, $196$ for albedo). Placed at indices `0..n_kp` of the state vector.
/// 2. **Spatial buffer (`ss_target`)**: Dense 70 m pixels within `window_buffer` pixels of the
///    core cell to prevent edge artifacts across coarse cell boundaries.
/// 3. **Quasi-Monte Carlo background (`ss_samp`)**: Up to `nsamp` 70 m pixels drawn via 2D Sobol
///    sampling across `full_ext` (`nb_coarse` coarse-cell rings) to anchor the surrounding coarse
///    bias states without solving the full dense tile.
#[allow(clippy::too_many_arguments)]
fn solve_window(
    inp: &FusionInputs<'_>,
    k: usize,
    l: usize,
    window_origin: [f64; 2],
    window_csize: [f64; 2],
    window_ndims: [usize; 2],
    target_origin: [f64; 2],
    target_csize: [f64; 2],
    target_ndims: [usize; 2],
    sgn_target: [f64; 2],
    abs_fine_csize: [f64; 2],
    abs_coarse_csize: [f64; 2],
) -> WindowResult {
    // 1. Define spatial extents: core coarse cell, dense fine buffer, and outer coarse neighborhood.
    let bbox_centroid = [
        window_origin[0] + (k - 1) as f64 * window_csize[0],
        window_origin[1] + (l - 1) as f64 * window_csize[1],
    ];
    let window_bbox = bbox_from_centroid(bbox_centroid, window_csize);

    let buffer_ext = [
        [
            window_bbox[0][0] + inp.window_buffer * (-1.01) * target_csize[0],
            window_bbox[0][1] + inp.window_buffer * 1.01 * target_csize[0],
        ],
        [
            window_bbox[1][0] + inp.window_buffer * (-1.01) * target_csize[1],
            window_bbox[1][1] + inp.window_buffer * 1.01 * target_csize[1],
        ],
    ];

    let ext_fine = find_overlapping_ext(buffer_ext[0], buffer_ext[1], target_origin, target_csize);
    let ext_coarse =
        find_overlapping_ext(buffer_ext[0], buffer_ext[1], window_origin, window_csize);
    let exx = [
        [
            window_bbox[0][0] + (-inp.nb_coarse - 0.01) * window_csize[0],
            window_bbox[0][1] + (inp.nb_coarse + 0.01) * window_csize[0],
        ],
        [
            window_bbox[1][0] + (-inp.nb_coarse - 0.01) * window_csize[1],
            window_bbox[1][1] + (inp.nb_coarse + 0.01) * window_csize[1],
        ],
    ];
    let full_ext = merge_extents(&[ext_fine, ext_coarse, exx], sgn_target);

    // 2. Assemble deduplicated fine-scale state indices: core -> buffer -> Sobol background.
    let target_ij = find_all_ij_ext(
        window_bbox[0],
        window_bbox[1],
        target_origin,
        target_csize,
        target_ndims,
        false,
    );
    let ss_target = find_all_ij_ext(
        buffer_ext[0],
        buffer_ext[1],
        target_origin,
        target_csize,
        target_ndims,
        true,
    );
    let ss_samp = sobol_bau_ij(
        full_ext[0],
        full_ext[1],
        target_origin,
        target_csize,
        target_ndims,
        inp.nsamp,
    );

    let mut bau_ij: Vec<[usize; 2]> =
        Vec::with_capacity(target_ij.len() + ss_target.len() + ss_samp.len());
    for &p in target_ij
        .iter()
        .chain(ss_target.iter())
        .chain(ss_samp.iter())
    {
        if !bau_ij.contains(&p) {
            bau_ij.push(p);
        }
    }

    let nf = bau_ij.len();
    let n_kp = target_ij.len();
    let bau_xy = get_sij_from_ij(&bau_ij, target_origin, target_csize);

    // 3. Identify all coarse cells intersecting `full_ext` and reorder so the target cell
    //    `(k, l)` sits first at state index `nf`.
    let coarse_ij = find_all_ij_ext(
        full_ext[0],
        full_ext[1],
        window_origin,
        window_csize,
        window_ndims,
        false,
    );
    let coarse_xy = get_sij_from_ij(&coarse_ij, window_origin, window_csize);

    let kp_bias = coarse_xy
        .iter()
        .position(|&c| (c[0] - bbox_centroid[0]).abs() + (c[1] - bbox_centroid[1]).abs() == 0.0)
        .unwrap_or(0);

    let nb = coarse_ij.len();
    let mut pp = Vec::with_capacity(nb);
    pp.push(kp_bias);
    for idx in 0..nb {
        if idx != kp_bias {
            pp.push(idx);
        }
    }

    // Total state dimension n = nf (fine 70 m pixels) + nb (coarse bias states).
    let n = nf + nb;

    // 4. Initialize state vector x_cur, posterior covariance p_cur, and process noise Q (W).
    let mut x_cur = vec![0.0f64; n];
    let mut p_cur = Mat::<f64>::zeros(n, n);
    let mut q_mat = Mat::<f64>::zeros(n, n);
    let mut sqrt_pars = vec![0.0f64; nf];

    for (idx, &[i, j]) in bau_ij.iter().enumerate() {
        let ii = i - 1;
        let jj = j - 1;
        x_cur[idx] = inp.prior_mean[[ii, jj]];
        p_cur[(idx, idx)] = inp.prior_var[[ii, jj]];
        sqrt_pars[idx] = inp.cov_scale[[ii, jj]];
    }

    // Fine-scale GP innovation covariance W_x (ATBD Eq. 2a):
    // Q[r, c] = tau_r * exp(-dist(r, c) / coarse_cell_size) * tau_c, with small diagonal nugget 1e-10.
    let inv_range = 1.0 / inp.coarse_cell_size;
    for r in 0..nf {
        let sr = sqrt_pars[r];
        let xr = bau_xy[r][0];
        let yr = bau_xy[r][1];
        q_mat[(r, r)] = sr * sr * (1.0 + 1e-10);
        for c in (r + 1)..nf {
            let dist = (xr - bau_xy[c][0]).hypot(yr - bau_xy[c][1]);
            let corr = (-dist * inv_range).exp();
            let val = sr * corr * sqrt_pars[c];
            q_mat[(r, c)] = val;
            q_mat[(c, r)] = val;
        }
    }

    // Coarse bias states and diagonal random-walk innovation variance W_b = 1e-6 * I (ATBD Eq. 2b).
    let mut bias_ij_ordered = Vec::with_capacity(nb);
    let mut bias_xy_ordered = Vec::with_capacity(nb);
    for (b_pos, &orig_idx) in pp.iter().enumerate() {
        let [ci, cj] = coarse_ij[orig_idx];
        bias_ij_ordered.push([ci, cj]);
        bias_xy_ordered.push(coarse_xy[orig_idx]);
        let st = nf + b_pos;
        x_cur[st] = inp.prior_bias_mean[[ci - 1, cj - 1]];
        p_cur[(st, st)] = inp.prior_bias_var[[ci - 1, cj - 1]];
        q_mat[(st, st)] = 1e-6;
    }

    // 5. Precompute coarse spatial-aggregation weights H_coarse (ATBD Eq. 1a):
    // Each row averages the active fine-scale BAUs falling inside coarse cell r:
    // (1 / |A_r|) * sum_{i in A_r} x_{i, t}.
    let hx = abs_coarse_csize[0] / 2.0 + 1e-12;
    let hy = abs_coarse_csize[1] / 2.0 + 1e-12;
    let mut h_coarse = vec![0.0f64; nb * nf];
    for r in 0..nb {
        let sx = bias_xy_ordered[r][0];
        let sy = bias_xy_ordered[r][1];
        let mut cnt = 0usize;
        for c in 0..nf {
            if (sx - bau_xy[c][0]).abs() <= hx && (sy - bau_xy[c][1]).abs() <= hy {
                h_coarse[r * nf + c] = 1.0;
                cnt += 1;
            }
        }
        if cnt > 0 {
            let inv_cnt = 1.0 / (cnt as f64);
            for c in 0..nf {
                h_coarse[r * nf + c] *= inv_cnt;
            }
        }
    }

    let fine_is_identity = (abs_fine_csize[0] - abs_coarse_csize[0]).abs() < 1e-12 && nf == nb;

    // Preallocate workspace buffers reused across all `n_times` daily Kalman filter steps.
    let mut x_pred = vec![0.0f64; n];
    let mut p_pred = Mat::<f64>::zeros(n, n);
    let max_m = nf + nb;
    let mut y_vec = Vec::with_capacity(max_m);
    let mut err_vars = Vec::with_capacity(max_m);
    let mut ht_buf = Mat::<f64>::zeros(max_m, n);
    let mut h_t_buf = Mat::<f64>::zeros(n, max_m);
    let mut hp_pt_buf = Mat::<f64>::zeros(n, max_m);
    let mut s_buf = Mat::<f64>::zeros(max_m, max_m);
    let mut rhs_buf = Mat::<f64>::zeros(max_m, n);
    let mut k_buf = Mat::<f64>::zeros(n, max_m);
    let mut hp_pred_buf = Mat::<f64>::zeros(max_m, n);
    let mut res_pred = Vec::with_capacity(max_m);

    let ar = inp.ar_par;
    let ar2 = ar * ar;

    // 6. Forward recursive Kalman filter pass over days t = 1..=n_times (ATBD Eqs. 3–6).
    for t in 1..=inp.n_times {
        // --- Predict Step (ATBD Eq. 4) ---
        // Propagate fine states via x_pred = ar * x_cur and coarse bias states via random walk.
        for idx in 0..nf {
            x_pred[idx] = ar * x_cur[idx];
        }
        x_pred[nf..n].copy_from_slice(&x_cur[nf..n]);
        for r in 0..n {
            for c in 0..n {
                let mult = if r < nf && c < nf {
                    ar2
                } else if r < nf || c < nf {
                    ar
                } else {
                    1.0
                };
                p_pred[(r, c)] = mult * p_cur[(r, c)] + q_mat[(r, c)];
            }
        }

        // --- Assemble Available Observations y_t and Observation Matrix F_t (ATBD Eq. 3) ---
        y_vec.clear();
        err_vars.clear();
        let mut m = 0usize;

        // Append cloud-free fine-resolution HLS observations (ATBD Eq. 1b: Y^f_{i,t} = x_{i,t} + eps^f).
        if let Some(f_pos) = inp.fine_dates.iter().position(|&d| d == t) {
            if fine_is_identity {
                for (r, &[bi, bj]) in bau_ij.iter().enumerate() {
                    let val = inp.fine_data[[bi - 1, bj - 1, f_pos]];
                    if !val.is_nan() {
                        for col in 0..n {
                            let h_val = if col == r { 1.0 } else { 0.0 };
                            ht_buf[(m, col)] = h_val;
                            h_t_buf[(col, m)] = h_val;
                        }
                        y_vec.push(val);
                        err_vars.push(1e-6);
                        m += 1;
                    }
                }
            } else {
                let fhx = abs_fine_csize[0] / 2.0 + 1e-12;
                let fhy = abs_fine_csize[1] / 2.0 + 1e-12;
                for (r, &[bi, bj]) in bau_ij.iter().enumerate() {
                    let val = inp.fine_data[[bi - 1, bj - 1, f_pos]];
                    if !val.is_nan() {
                        let sx = bau_xy[r][0];
                        let sy = bau_xy[r][1];
                        let mut cnt = 0usize;
                        for col in 0..n {
                            ht_buf[(m, col)] = 0.0;
                            h_t_buf[(col, m)] = 0.0;
                        }
                        for c in 0..nf {
                            if (sx - bau_xy[c][0]).abs() <= fhx && (sy - bau_xy[c][1]).abs() <= fhy
                            {
                                ht_buf[(m, c)] = 1.0;
                                cnt += 1;
                            }
                        }
                        if cnt > 0 {
                            let inv_cnt = 1.0 / (cnt as f64);
                            for c in 0..nf {
                                let h_val = ht_buf[(m, c)] * inv_cnt;
                                ht_buf[(m, c)] = h_val;
                                h_t_buf[(c, m)] = h_val;
                            }
                        }
                        y_vec.push(val);
                        err_vars.push(1e-6);
                        m += 1;
                    }
                }
            }
        }

        // Append coarse VIIRS observations (ATBD Eq. 1a: Y^c_{j,t} = mean(x_{A_j,t}) + b_{j,t} + eps^c).
        if let Some(c_pos) = inp.coarse_dates.iter().position(|&d| d == t) {
            for (r, &[ci, cj]) in bias_ij_ordered.iter().enumerate() {
                let val = inp.coarse_data[[ci - 1, cj - 1, c_pos]];
                if !val.is_nan() {
                    for c in 0..nf {
                        let h_val = h_coarse[r * nf + c];
                        ht_buf[(m, c)] = h_val;
                        h_t_buf[(c, m)] = h_val;
                    }
                    for b in 0..nb {
                        let h_val = if b == r { 1.0 } else { 0.0 };
                        ht_buf[(m, nf + b)] = h_val;
                        h_t_buf[(nf + b, m)] = h_val;
                    }
                    y_vec.push(val);
                    err_vars.push(1e-6);
                    m += 1;
                }
            }
        }

        // If no fine or coarse observations exist on day t, propagate prior mean and inflated
        // covariance forward directly (m_t = m_{t-1}, C_t = C_{t-1} + W).
        if m == 0 {
            x_cur.copy_from_slice(&x_pred);
            p_cur.copy_from(&p_pred);
            continue;
        }

        // --- Kalman Gain & Posterior Update (ATBD Eqs. 5–6) ---
        let ht = ht_buf.as_ref().submatrix(0, 0, m, n); // F_t (m x n)
        let h_t = h_t_buf.as_ref().submatrix(0, 0, n, m); // F_t^T (n x m)
        let mut hp_pt = hp_pt_buf.as_mut().submatrix_mut(0, 0, n, m); // P_pred * F_t^T
        let mut s_mat = s_buf.as_mut().submatrix_mut(0, 0, m, m); // Innovation covariance S
        let mut rhs = rhs_buf.as_mut().submatrix_mut(0, 0, m, n);
        let mut k_mat = k_buf.as_mut().submatrix_mut(0, 0, n, m); // Kalman gain K_t
        let mut hp_pred = hp_pred_buf.as_mut().submatrix_mut(0, 0, m, n); // F_t * P_pred

        // hp_pt = P_pred * F_t^T
        matmul(
            hp_pt.as_mut(),
            p_pred.as_ref(),
            h_t,
            None,
            1.0,
            Parallelism::None,
        );

        // Innovation covariance S = F_t * P_pred * F_t^T + V
        matmul(
            s_mat.as_mut(),
            ht,
            hp_pt.as_ref(),
            None,
            1.0,
            Parallelism::None,
        );
        for idx in 0..m {
            s_mat[(idx, idx)] += err_vars[idx];
        }

        // Solve S * K_t^T = (P_pred * F_t^T)^T via Cholesky factorization (with LU fallback).
        for r in 0..m {
            for c in 0..n {
                rhs[(r, c)] = hp_pt[(c, r)];
            }
        }
        match s_mat.as_ref().cholesky(faer::Side::Lower) {
            Ok(chol) => {
                chol.solve_in_place(rhs.as_mut());
            }
            Err(_) => {
                let lu = s_mat.as_ref().partial_piv_lu();
                lu.solve_in_place(rhs.as_mut());
            }
        }
        for r in 0..n {
            for c in 0..m {
                k_mat[(r, c)] = rhs[(c, r)];
            }
        }

        // Innovation residual: r_t = y_t - F_t * x_pred
        res_pred.clear();
        for r in 0..m {
            let mut hx = 0.0;
            for c in 0..n {
                hx += ht[(r, c)] * x_pred[c];
            }
            res_pred.push(y_vec[r] - hx);
        }

        // Posterior state mean update (ATBD Eq. 5): x_cur = x_pred + K_t * (y_t - F_t * x_pred)
        for r in 0..n {
            let mut delta = 0.0;
            for c in 0..m {
                delta += k_mat[(r, c)] * res_pred[c];
            }
            x_cur[r] = x_pred[r] + delta;
        }

        // Posterior covariance update (ATBD Eq. 6): P_cur = P_pred - K_t * (F_t * P_pred)
        matmul(
            hp_pred.as_mut(),
            ht,
            p_pred.as_ref(),
            None,
            1.0,
            Parallelism::None,
        );

        p_cur.copy_from(&p_pred);
        matmul(
            p_cur.as_mut(),
            k_mat.as_ref(),
            hp_pred.as_ref(),
            Some(1.0),
            -1.0,
            Parallelism::None,
        );
    }

    // 7. Extract posterior estimates for the central coarse cell's target 70 m pixels (0..n_kp)
    //    and central coarse bias state (index `nf`).
    let mut target_mean = Vec::with_capacity(n_kp);
    let mut target_sd = Vec::with_capacity(n_kp);
    for idx in 0..n_kp {
        target_mean.push(x_cur[idx]);
        target_sd.push(p_cur[(idx, idx)].max(0.0).sqrt());
    }

    let bias_mean = x_cur[nf];
    let bias_sd = p_cur[(nf, nf)].max(0.0);

    WindowResult {
        target_ij,
        bias_ij: bias_ij_ordered[0],
        target_mean,
        target_sd,
        bias_mean,
        bias_sd,
    }
}
