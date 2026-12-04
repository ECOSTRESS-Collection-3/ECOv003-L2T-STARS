//! PyO3 Python extension module (`_stars_rust`) exposing the native Rust STARS
//! multi-sensor data fusion engine to the `ECOv003_L2T_STARS` Python package.
//!
//! # Architecture & Modules
//! - [`covariance`]: Computes effective sample size ($N_{\text{eff}}$) scaling and
//!   estimates local day-to-day process innovation variance ($\tau_i^2$) from
//!   coarse VIIRS temporal first-differences.
//! - [`kalman`]: Runs the parallel block-wise state-space Kalman filter across
//!   MGRS coarse grid cells (`rayon` + `faer`), jointly estimating 70 m
//!   NDVI/albedo fields and dynamic coarse-sensor bias fields.
//! - [`sobol`]: Generates deterministic 2D Sobol low-discrepancy sequences
//!   matching Julia `Sobol.jl` to subsample background Basic Areal Units (BAUs).
//! - [`spatial`]: Handles 1-based raster indexing, half-open boundary intervals,
//!   and multi-resolution MGRS grid alignment (70 m fine vs. 490 m / 980 m coarse).
//!
//! # Python-Rust Boundary
//! All computationally intensive array operations release the Python GIL via
//! `py.detach(...)` so multi-threaded `rayon` execution proceeds without blocking
//! the Python interpreter.

pub mod covariance;
pub mod kalman;
pub mod sobol;
pub mod spatial;

use numpy::{
    PyArray2, PyReadonlyArray1, PyReadonlyArray2, PyReadonlyArray3, PyUntypedArrayMethods,
};
use pyo3::exceptions::PyValueError;
use pyo3::prelude::*;

use crate::covariance::{compute_n_eff, fast_var_est};
use crate::kalman::{run_scene_fusion, FusionInputs};

/// Return tuple for [`fuse_stars_product`]:
/// `(fused_mean, fused_sd, fused_bias, fused_bias_sd)` as 2D NumPy `float64` arrays.
type FusionOutput<'py> = (
    Bound<'py, PyArray2<f64>>,
    Bound<'py, PyArray2<f64>>,
    Bound<'py, PyArray2<f64>>,
    Bound<'py, PyArray2<f64>>,
);

/// Verifies that the compiled `_stars_rust` extension is importable and reports
/// the active `rayon` thread pool size.
#[pyfunction]
fn smoke_test() -> PyResult<String> {
    let n_threads = rayon::current_num_threads();
    Ok(format!("_stars_rust active (rayon threads: {})", n_threads))
}

/// Estimates coarse-cell fine-scale process innovation variance $\tau^2$ (`(nx, ny)`)
/// from a trailing coarse VIIRS timeseries cube (`(nx, ny, nt)`).
///
/// # Algorithm Steps (ATBD Section 3.4, Eq. 2a)
/// 1. Derives the integer spatial aggregation factor `agg_scale = coarse_cell_size / fine_cell_size`
///    (e.g., `7` for 490 m / 70 m NDVI; `14` for 980 m / 70 m albedo).
/// 2. Computes the effective sample size $N_{\text{eff}}$ via [`compute_n_eff`] using a
///    Matérn $\nu = 3/2$ kernel (`range = 2.0`, `smoothness = 1.5`) to account for
///    spatial correlation among sub-pixels inside each coarse cell.
/// 3. Releases the Python GIL and computes the sample variance of consecutive temporal
///    first-differences across each cell's timeseries via [`fast_var_est`], scaling
///    by $N_{\text{eff}}$ (falling back to `default_var` when fewer than `min_num_obs`
///    valid observations exist).
#[pyfunction]
#[pyo3(signature = (coarse_cov_stack, coarse_cell_size, fine_cell_size, min_num_obs=8, default_var=1e-4))]
fn estimate_spatial_variance<'py>(
    py: Python<'py>,
    coarse_cov_stack: PyReadonlyArray3<'py, f64>,
    coarse_cell_size: f64,
    fine_cell_size: f64,
    min_num_obs: usize,
    default_var: f64,
) -> PyResult<Bound<'py, PyArray2<f64>>> {
    let shape = coarse_cov_stack.shape();
    let (nx, ny, nt) = (shape[0], shape[1], shape[2]);
    let slice = coarse_cov_stack
        .as_slice()
        .map_err(|_| PyValueError::new_err("coarse_cov_stack must be C-contiguous float64"))?;

    let agg_scale = (coarse_cell_size / fine_cell_size).round() as usize;
    let n_eff = compute_n_eff(agg_scale, 2.0, 1.5);
    let sp_var = py.detach(|| fast_var_est(slice, nx, ny, nt, n_eff, min_num_obs, default_var));

    let arr = ndarray::Array2::from_shape_vec((nx, ny), sp_var)
        .map_err(|e| PyValueError::new_err(format!("shape error: {e}")))?;
    Ok(PyArray2::from_owned_array(py, arr))
}

/// Fuses coarse daily VIIRS observations and fine-resolution HLS observations over a
/// trailing assimilation window into gap-filled 70 m imagery with quantified uncertainty
/// and dynamic coarse-sensor bias estimates.
///
/// # Parameters
/// - `coarse_stack`, `coarse_time_indices`: Coarse VIIRS observations `(nx_c, ny_c, nt_c)`
///   and their 1-based day indices within `1..=target_time_index`.
/// - `fine_stack`, `fine_time_indices`: Fine HLS observations `(nx_f, ny_f, nt_f)` on the
///   70 m MGRS grid and their 1-based day indices.
/// - `coarse_origin`, `coarse_cell_size`, `fine_origin`, `fine_cell_size`: Spatial grid
///   origins (cell `(1, 1)` centers) and signed pixel spacings in tile CRS meters.
/// - `prior_mean`, `prior_var`: Initial fine-scale state mean and variance `(nx_f, ny_f)`
///   (loaded from a preceding `L2T_STARS` granule or cold-start prior).
/// - `prior_bias_mean`, `prior_bias_var`: Initial coarse-sensor bias state mean and variance
///   `(nx_c, ny_c)`.
/// - `cov_scale`: Interpolated 70 m day-to-day innovation standard deviation $\tau_i$ `(nx_f, ny_f)`.
/// - `coarse_res_scalar`: Spatial correlation length $\sigma$ (in meters) for the GP kernel.
/// - `target_time_index`: Number of daily steps $T$ in the forward Kalman filter pass.
/// - `num_workers`: Number of `rayon` worker threads for parallel window execution.
/// - `nsamp`, `window_buffer`, `cov_wt`, `nb_coarse`: Moving-window buffer, Sobol QMC sample
///   count, covariance weight, and coarse neighborhood ring hyperparameters.
///
/// # Returns
/// Tuple `(fused_mean, fused_sd, fused_bias, fused_bias_sd)` containing posterior 70 m
/// estimates/uncertainties `(nx_f, ny_f)` and posterior coarse bias estimates/variances
/// `(nx_c, ny_c)`.
#[pyfunction]
#[pyo3(signature = (
    coarse_stack,
    coarse_time_indices,
    fine_stack,
    fine_time_indices,
    coarse_origin,
    coarse_cell_size,
    fine_origin,
    fine_cell_size,
    prior_mean,
    prior_var,
    prior_bias_mean,
    prior_bias_var,
    cov_scale,
    coarse_res_scalar,
    target_time_index,
    num_workers=8,
    nsamp=100,
    window_buffer=4.0,
    cov_wt=0.2,
    nb_coarse=2.0
))]
#[allow(clippy::too_many_arguments)]
fn fuse_stars_product<'py>(
    py: Python<'py>,
    coarse_stack: PyReadonlyArray3<'py, f64>,
    coarse_time_indices: PyReadonlyArray1<'py, usize>,
    fine_stack: PyReadonlyArray3<'py, f64>,
    fine_time_indices: PyReadonlyArray1<'py, usize>,
    coarse_origin: [f64; 2],
    coarse_cell_size: [f64; 2],
    fine_origin: [f64; 2],
    fine_cell_size: [f64; 2],
    prior_mean: PyReadonlyArray2<'py, f64>,
    prior_var: PyReadonlyArray2<'py, f64>,
    prior_bias_mean: PyReadonlyArray2<'py, f64>,
    prior_bias_var: PyReadonlyArray2<'py, f64>,
    cov_scale: PyReadonlyArray2<'py, f64>,
    coarse_res_scalar: f64,
    target_time_index: usize,
    num_workers: usize,
    nsamp: usize,
    window_buffer: f64,
    cov_wt: f64,
    nb_coarse: f64,
) -> PyResult<FusionOutput<'py>> {
    let coarse_times = coarse_time_indices
        .as_slice()
        .map_err(|_| PyValueError::new_err("coarse_time_indices must be contiguous"))?;
    let fine_times = fine_time_indices
        .as_slice()
        .map_err(|_| PyValueError::new_err("fine_time_indices must be contiguous"))?;

    let inp = FusionInputs {
        coarse_data: coarse_stack.as_array(),
        coarse_dates: coarse_times,
        fine_data: fine_stack.as_array(),
        fine_dates: fine_times,
        coarse_origin,
        coarse_csize: coarse_cell_size,
        fine_origin,
        fine_csize: fine_cell_size,
        prior_mean: prior_mean.as_array(),
        prior_var: prior_var.as_array(),
        prior_bias_mean: prior_bias_mean.as_array(),
        prior_bias_var: prior_bias_var.as_array(),
        cov_scale: cov_scale.as_array(),
        coarse_cell_size: coarse_res_scalar,
        n_times: target_time_index,
        nsamp,
        window_buffer,
        cov_wt,
        phi: 0.001,
        ar_par: 1.0,
        nb_coarse,
    };

    // Release the Python GIL while the multi-threaded Rust solver processes the tile.
    let out = py.detach(|| run_scene_fusion(&inp, num_workers));

    Ok((
        PyArray2::from_owned_array(py, out.fused_mean),
        PyArray2::from_owned_array(py, out.fused_sd),
        PyArray2::from_owned_array(py, out.fused_bias),
        PyArray2::from_owned_array(py, out.fused_bias_sd),
    ))
}

/// Registers the `_stars_rust` Python extension module and its exported functions.
#[pymodule]
fn _stars_rust(m: &Bound<'_, PyModule>) -> PyResult<()> {
    m.add_function(wrap_pyfunction!(smoke_test, m)?)?;
    m.add_function(wrap_pyfunction!(estimate_spatial_variance, m)?)?;
    m.add_function(wrap_pyfunction!(fuse_stars_product, m)?)?;
    Ok(())
}
