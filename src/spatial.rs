//! Spatial grid indexing, bounding-box geometry, and multi-resolution coordinate
//! utilities for the STARS data fusion algorithm.
//!
//! # Coordinate & Indexing Conventions
//! - **1-based grid indices (`i`, `j`)**: Indices follow 1-based raster conventions
//!   (originating from the Julia reference implementation), where `(1, 1)` refers
//!   to the cell centered at `origin = [origin_x, origin_y]`.
//! - **Signed cell sizes**: `cell_size` can carry a negative sign (typically on the
//!   northing/y-axis, e.g., `-70.0` m) so top-down raster row ordering and extent
//!   directions are handled uniformly.
//! - **Multi-scale alignment**: Links coarse VIIRS cells (490 m for NDVI, 980 m
//!   for albedo) to their contained integer blocks ($7 \times 7$ or $14 \times 14$)
//!   of 70 m MGRS target pixels, as well as quasi-Monte Carlo (Sobol) background
//!   subsampling regions.

/// Clamped 1-based inclusive index bounds (`[i_min, i_max]`, `[j_min, j_max]`)
/// defining a rectangular sub-grid window (e.g., for quasi-Monte Carlo Sobol
/// background subsampling or moving-window block extraction).
#[derive(Clone, Copy, Debug)]
pub struct SobolBounds {
    pub i_min: isize,
    pub i_max: isize,
    pub j_min: isize,
    pub j_max: isize,
}

/// Maps a scalar spatial coordinate `target` to its nearest 1-based grid cell index
/// given the center coordinate of cell 1 (`origin`) and signed `cell_size`.
#[inline]
pub fn find_nearest_ind(target: f64, origin: f64, cell_size: f64) -> isize {
    ((target - origin) / cell_size + 1.0).round() as isize
}

/// Converts a 1D coordinate interval `ext = [start, end]` into inclusive 1-based
/// grid cell index bounds `[min_ind, max_ind]` whose cell centers lie within `ext`.
///
/// Uses `ceil` on the lower bound and `floor` on the upper bound in continuous
/// 1-based index space so only cells whose centers fall inside `[ext[0], ext[1]]`
/// are included.
#[inline]
pub fn find_nearest_inds_ext(ext: [f64; 2], origin: f64, cellsize: f64) -> [isize; 2] {
    let ind1 = (ext[0] - origin) / cellsize + 1.0;
    let ind2 = (ext[1] - origin) / cellsize + 1.0;
    [ind1.ceil() as isize, ind2.floor() as isize]
}

/// Computes clamped 1-based grid index bounds (`SobolBounds`) for a 2D spatial extent
/// (`x_ext`, `y_ext`) within a raster of dimensions `ndims = [nx, ny]`.
///
/// Used to constrain moving-window and Sobol background sample candidate indices
/// to valid tile boundaries `[1, nx] × [1, ny]`.
pub fn get_ij_from_sij(
    x_ext: [f64; 2],
    y_ext: [f64; 2],
    origin: [f64; 2],
    cell_size: [f64; 2],
    ndims: [usize; 2],
) -> SobolBounds {
    let is = find_nearest_inds_ext(x_ext, origin[0], cell_size[0]);
    let js = find_nearest_inds_ext(y_ext, origin[1], cell_size[1]);
    let nx = ndims[0] as isize;
    let ny = ndims[1] as isize;
    SobolBounds {
        i_min: is[0].clamp(1, nx),
        i_max: is[1].clamp(1, nx),
        j_min: js[0].clamp(1, ny),
        j_max: js[1].clamp(1, ny),
    }
}

/// Enumerates all 1-based `[i, j]` pixel coordinates whose centers fall within the
/// 2D spatial extent `[ext_ti, ext_tj]`, clipped to `[1, n_dims[0]] × [1, n_dims[1]]`.
///
/// When `inclusive` is `false`, the upper extent boundary is nudged inward by
/// `1e-8` along the axis direction (`signum`) to treat the interval as half-open
/// `[start, end)` and prevent boundary-aligned pixels from double-counting across
/// adjacent coarse cells ($A_j$).
pub fn find_all_ij_ext(
    ext_ti: [f64; 2],
    ext_tj: [f64; 2],
    origin: [f64; 2],
    cellsize: [f64; 2],
    n_dims: [usize; 2],
    inclusive: bool,
) -> Vec<[usize; 2]> {
    let (oi, oj) = (origin[0], origin[1]);
    let (c, r) = (cellsize[0], cellsize[1]);

    let mut eti = ext_ti;
    let mut etj = ext_tj;
    if !inclusive {
        // Nudge upper boundary inward so exact cell-edge coordinates map exclusively
        // to the preceding cell rather than bleeding into the neighbor.
        eti[1] -= c.signum() * 1e-8;
        etj[1] -= r.signum() * 1e-8;
    }

    let mut is = find_nearest_inds_ext(eti, oi, c);
    let mut js = find_nearest_inds_ext(etj, oj, r);
    let nx = n_dims[0] as isize;
    let ny = n_dims[1] as isize;

    // Verify that the requested interval overlaps the valid [1..=nx, 1..=ny] domain.
    if (is[0] > 0 || is[1] > 0)
        && (js[0] > 0 || js[1] > 0)
        && (is[0] <= nx || is[1] <= nx)
        && (js[0] <= ny || js[1] <= ny)
    {
        is[0] = is[0].clamp(1, nx);
        is[1] = is[1].clamp(1, nx);
        js[0] = js[0].clamp(1, ny);
        js[1] = js[1].clamp(1, ny);

        let mut out = Vec::with_capacity(((is[1] - is[0] + 1) * (js[1] - js[0] + 1)) as usize);
        for i in is[0]..=is[1] {
            for j in js[0]..=js[1] {
                out.push([i as usize, j as usize]);
            }
        }
        out
    } else {
        Vec::new()
    }
}

/// Converts a slice of 1-based `[i, j]` grid indices into their spatial cell-center
/// coordinates `[x, y]` using `origin + cell_size * (index - 1)`.
#[inline]
pub fn get_sij_from_ij(ijs: &[[usize; 2]], origin: [f64; 2], cell_size: [f64; 2]) -> Vec<[f64; 2]> {
    ijs.iter()
        .map(|&ij| {
            [
                origin[0] + cell_size[0] * ((ij[0] as f64) - 1.0),
                origin[1] + cell_size[1] * ((ij[1] as f64) - 1.0),
            ]
        })
        .collect()
}

/// Returns the 2D outer bounding box `[[x_min, x_max], [y_min, y_max]]` of a single
/// grid cell centered at `target` with signed `cell_size`.
#[inline]
pub fn bbox_from_centroid(target: [f64; 2], cell_size: [f64; 2]) -> [[f64; 2]; 2] {
    [
        [
            target[0] - 0.5 * cell_size[0],
            target[0] + 0.5 * cell_size[0],
        ],
        [
            target[1] - 0.5 * cell_size[1],
            target[1] + 0.5 * cell_size[1],
        ],
    ]
}

/// Snaps a target spatial extent `[ext_ti, ext_tj]` outward to the exact outer edges
/// of all overlapping grid cells on a target grid defined by `origin` and `cell_size`.
///
/// Used during multi-resolution spatial aggregation to find the minimal coarse-grid
/// footprint covering a given fine-scale block or buffer window.
pub fn find_overlapping_ext(
    ext_ti: [f64; 2],
    ext_tj: [f64; 2],
    origin: [f64; 2],
    cell_size: [f64; 2],
) -> [[f64; 2]; 2] {
    let (oi, oj) = (origin[0], origin[1]);
    let (c, r) = (cell_size[0], cell_size[1]);

    // Treat upper bound as half-open [start, end) so an extent ending right on a
    // cell boundary does not pull in an extra adjacent cell.
    let eti = [ext_ti[0], ext_ti[1] - c.signum() * 1e-9];
    let etj = [ext_tj[0], ext_tj[1] - r.signum() * 1e-9];

    let is = [
        find_nearest_ind(eti[0], oi, c),
        find_nearest_ind(eti[1], oi, c),
    ];
    let js = [
        find_nearest_ind(etj[0], oj, r),
        find_nearest_ind(etj[1], oj, r),
    ];

    // Reconstruct cell centers for the first and last overlapping indices,
    // then expand by half a cell width on each side to obtain outer cell edges.
    let si0 = oi + c * ((is[0] as f64) - 1.0);
    let si1 = oi + c * ((is[1] as f64) - 1.0);
    let sj0 = oj + r * ((js[0] as f64) - 1.0);
    let sj1 = oj + r * ((js[1] as f64) - 1.0);

    [
        [si0 - 0.5 * cell_size[0], si1 + 0.5 * cell_size[0]],
        [sj0 - 0.5 * cell_size[1], sj1 + 0.5 * cell_size[1]],
    ]
}

/// Computes the union bounding extent across multiple 2D extents `exts`, preserving
/// axis orientation according to the signs of `sgns` (e.g., `[max_y, min_y]` when
/// `sgns[1] < 0.0` for north-up/top-down raster coordinates).
pub fn merge_extents(exts: &[[[f64; 2]; 2]], sgns: [f64; 2]) -> [[f64; 2]; 2] {
    let mut min_x = f64::INFINITY;
    let mut max_x = f64::NEG_INFINITY;
    let mut min_y = f64::INFINITY;
    let mut max_y = f64::NEG_INFINITY;

    for ext in exts {
        for &v in &ext[0] {
            if v < min_x {
                min_x = v;
            }
            if v > max_x {
                max_x = v;
            }
        }
        for &v in &ext[1] {
            if v < min_y {
                min_y = v;
            }
            if v > max_y {
                max_y = v;
            }
        }
    }

    let ex = if sgns[0] < 0.0 {
        [max_x, min_x]
    } else {
        [min_x, max_x]
    };
    let ey = if sgns[1] < 0.0 {
        [max_y, min_y]
    } else {
        [min_y, max_y]
    };
    [ex, ey]
}
