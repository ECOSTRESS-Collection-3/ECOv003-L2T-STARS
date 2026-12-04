//! Quasi-Monte Carlo (QMC) 2D Sobol sequence generator and Basic Areal Unit (BAU)
//! background subsampling for the STARS block-wise Kalman filter.
//!
//! # Role in the STARS Algorithm
//! To achieve scalability across large MGRS tiles (1,568 × 1,568 pixels at 70 m),
//! STARS solves the state-space Kalman filter on moving spatial blocks consisting
//! of a target core region, an immediate spatial buffer, and a sparse quasi-Monte
//! Carlo background subsample of Basic Areal Units (70 m pixels).
//!
//! Using a low-discrepancy 2D Sobol sequence rather than pseudo-random sampling
//! ensures uniform spatial coverage of the surrounding coarse-scale context while
//! keeping the state vector dimension $n$ tractable and deterministically reproducible
//! against the Julia `Sobol.jl` reference implementation.

use crate::spatial::find_nearest_ind;

/// 2D Sobol low-discrepancy sequence generator matching Julia `Sobol.jl` (`SobolSeq(2)`).
///
/// Uses 32-bit direction numbers (`v`) and Gray-code ordering (Antonov–Saleev
/// algorithm) so consecutive points differ by a single XOR operation:
/// - **Dimension 1**: degree $s = 1$, primitive polynomial coefficient $a = 0$,
///   initial direction integers $m = [1]$.
/// - **Dimension 2**: degree $s = 2$, primitive polynomial coefficient $a = 0$
///   ($x^2 + 1$), initial direction integers $m = [1, 3]$ (exact `Sobol.jl` table entry).
#[derive(Clone, Debug)]
pub struct SobolSeq2D {
    /// Precomputed 32-bit direction numbers $v_{d, i} = m_{d, i} \cdot 2^{31 - i}$
    /// for dimensions $d \in \{0, 1\}$ and bit positions $i \in [0, 31]$.
    v: [[u32; 32]; 2],
    /// Current 32-bit integer state vector in $[0, 2^{32})$.
    x: [u32; 2],
    /// Number of Gray-code transitions executed so far.
    count: u32,
}

impl SobolSeq2D {
    /// Initializes the 32-bit direction number tables for 2D Sobol generation
    /// and advances by one step so the first call to [`Self::next_point`] yields
    /// `[0.5, 0.5]`, matching `Sobol.next!` in Julia.
    pub fn new() -> Self {
        let mut v = [[0u32; 32]; 2];

        // Dimension 1: all direction integers m_i = 1, yielding v[0][i] = 2^(31 - i).
        for (i, slot) in v[0].iter_mut().enumerate() {
            *slot = 1u32 << (31 - i);
        }

        // Dimension 2: degree s = 2, polynomial x^2 + 1 (a = 0), m = [1, 3].
        // Recurrence: m_i = 4 * m_{i-2} XOR m_{i-2}.
        let mut m = [0u32; 32];
        m[0] = 1;
        m[1] = 3;
        for i in 2..32 {
            m[i] = (m[i - 2] << 2) ^ m[i - 2];
        }
        for i in 0..32 {
            v[1][i] = m[i] << (31 - i);
        }

        let mut seq = Self {
            v,
            x: [0, 0],
            count: 0,
        };
        // Skip the origin [0.0, 0.0] so the sequence starts at [0.5, 0.5].
        seq.step();
        seq
    }

    /// Advances the Sobol state by one Gray-code step using the index of the
    /// rightmost zero bit of `count` (`count.trailing_ones()`).
    #[inline]
    fn step(&mut self) {
        let c = self.count.trailing_ones() as usize;
        if c < 32 {
            self.x[0] ^= self.v[0][c];
            self.x[1] ^= self.v[1][c];
        }
        self.count = self.count.wrapping_add(1);
    }

    /// Returns the next 2D quasi-random point in $[0, 1)^2$ and advances the state.
    #[inline]
    pub fn next_point(&mut self) -> [f64; 2] {
        const SCALE: f64 = 1.0 / 4294967296.0; // 2^-32
        let out = [self.x[0] as f64 * SCALE, self.x[1] as f64 * SCALE];
        self.step();
        out
    }
}

impl Default for SobolSeq2D {
    fn default() -> Self {
        Self::new()
    }
}

/// Selects up to `nsamp` 1-based `[i, j]` Basic Areal Unit (BAU / 70 m pixel) indices
/// within the spatial extent `[x_ext, y_ext]` using a 2D Sobol sequence.
///
/// Exact port of Julia `sobol_bau_ij(ext_ti, ext_tj, origin, cell_size, n_dims; nsamp=100, inclusive=false)`:
/// 1. Converts `[x_ext, y_ext]` (treated as half-open `[start, end)`) into clamped
///    1-based index bounds `[i_min..=i_max, j_min..=j_max]` within `[1..=nx, 1..=ny]`.
/// 2. If the region contains fewer than or equal to `nsamp` pixels (`ni * nj <= nsamp`),
///    returns all pixels in the region exhaustively.
/// 3. Otherwise, draws `nsamp` points from [`SobolSeq2D`], maps them linearly onto
///    `[i_min, i_max] × [j_min, j_max]` with round-to-even (`round_ties_even`), and
///    deduplicates `[i, j]` pairs while preserving Sobol generation order.
pub fn sobol_bau_ij(
    x_ext: [f64; 2],
    y_ext: [f64; 2],
    origin: [f64; 2],
    cell_size: [f64; 2],
    ndims: [usize; 2],
    nsamp: usize,
) -> Vec<[usize; 2]> {
    let (oi, oj) = (origin[0], origin[1]);
    let (c, r) = (cell_size[0], cell_size[1]);

    // Nudge upper boundary inward (inclusive = false) to match half-open interval semantics.
    let eti = [x_ext[0], x_ext[1] - c.signum() * 1e-9];
    let etj = [y_ext[0], y_ext[1] - r.signum() * 1e-9];

    let mut is = [
        find_nearest_ind(eti[0], oi, c),
        find_nearest_ind(eti[1], oi, c),
    ];
    let mut js = [
        find_nearest_ind(etj[0], oj, r),
        find_nearest_ind(etj[1], oj, r),
    ];

    let nx = ndims[0] as isize;
    let ny = ndims[1] as isize;

    // Ensure the requested extent intersects the valid [1..=nx, 1..=ny] raster grid.
    if (is[0] > 0 || is[1] > 0)
        && (js[0] > 0 || js[1] > 0)
        && (is[0] <= nx || is[1] <= nx)
        && (js[0] <= ny || js[1] <= ny)
    {
        is[0] = is[0].clamp(1, nx);
        is[1] = is[1].clamp(1, nx);
        js[0] = js[0].clamp(1, ny);
        js[1] = js[1].clamp(1, ny);

        let ni = (is[1] - is[0] + 1).max(0) as usize;
        let nj = (js[1] - js[0] + 1).max(0) as usize;

        if nsamp >= ni * nj {
            // Fewer candidate pixels than requested samples: enumerate every pixel in the box.
            let mut result = Vec::with_capacity(ni * nj);
            for i in is[0]..=is[1] {
                for j in js[0]..=js[1] {
                    result.push([i as usize, j as usize]);
                }
            }
            result
        } else {
            // Subsample the rectangular domain using 2D Sobol points mapped with round-to-even
            // (matching Julia's default `round(Int, ...)` banker's rounding).
            let lb = [is[0] as f64, js[0] as f64];
            let ub = [is[1] as f64, js[1] as f64];
            let span0 = ub[0] - lb[0];
            let span1 = ub[1] - lb[1];

            let mut seq = SobolSeq2D::new();
            let mut result: Vec<[usize; 2]> = Vec::with_capacity(nsamp);

            for _ in 0..nsamp {
                let u = seq.next_point();
                let i = (lb[0] + u[0] * span0).round_ties_even() as usize;
                let j = (lb[1] + u[1] * span1).round_ties_even() as usize;
                let pair = [i, j];
                if !result.contains(&pair) {
                    result.push(pair);
                }
            }
            result
        }
    } else {
        Vec::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Verifies that the first 8 points of `SobolSeq2D` match `Sobol.jl` (`SobolSeq(2)`).
    #[test]
    fn test_sobol_first_points_match_sobol_jl() {
        let mut s = SobolSeq2D::new();
        let expected = [
            [0.5, 0.5],
            [0.75, 0.25],
            [0.25, 0.75],
            [0.375, 0.375],
            [0.875, 0.875],
            [0.625, 0.125],
            [0.125, 0.625],
            [0.1875, 0.3125],
        ];
        for exp in expected {
            let p = s.next_point();
            assert!((p[0] - exp[0]).abs() < 1e-12);
            assert!((p[1] - exp[1]).abs() < 1e-12);
        }
    }
}
