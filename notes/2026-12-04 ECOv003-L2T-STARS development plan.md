# `ECOv003-L2T-STARS` Comprehensive Development History, Architecture & `v1.20.0` Plan

**Repository:** `ECOSTRESS-Collection-3/ECOv003-L2T-STARS`  
**Active Development Branch:** `fixing_downloader` (tracking `upstream/fixing_downloader`)  
**Release Span:** `v1.0.1` (November 12, 2024) – `v1.20.0` (In Development, December 4, 2026)  
**Open Tracking Issues:** [GH #96](https://github.com/ECOSTRESS-Collection-3/ECOv003-L2T-STARS/issues/96), [GH #99](https://github.com/ECOSTRESS-Collection-3/ECOv003-L2T-STARS/issues/99), [GH #100](https://github.com/ECOSTRESS-Collection-3/ECOv003-L2T-STARS/issues/100)  
**Prior Closed Issues:** [GH #90](https://github.com/ECOSTRESS-Collection-3/ECOv003-L2T-STARS/issues/90), [GH #94](https://github.com/ECOSTRESS-Collection-3/ECOv003-L2T-STARS/issues/94), [GH #95](https://github.com/ECOSTRESS-Collection-3/ECOv003-L2T-STARS/issues/95)  
**Reference I&T DAG Run:** `EcostressDAG_Col3.46000.0802.20261116T001911117` (807 logs scanned; 51 unique signatures)

---

## 1. Executive Summary for `v1.20.0`

Release `v1.20.0` (developed on `fixing_downloader`) addresses the remaining performance, security, documentation, and operational deployment items identified after the `v1.18.0`/`v1.19.0` Rust fusion and JPSS cutover releases:

1. **Downloader & Scene-Level Connection Reuse ([GH #100](https://github.com/ECOSTRESS-Collection-3/ECOv003-L2T-STARS/issues/100) — Implemented & Tested):** Eliminates ~4.5 minutes/tile of redundant client initialization and shared-filesystem metadata scanning overhead in `ECOv003_DL` / `L2T_STARS` (~3 hours $\rightarrow$ ~45 minutes per scene) by hoisting `SentinelTileGrid`, `HLS2Connection`, and `VCD43NRT` out of the per-tile loop and injecting them into `L2T_STARS(..., sources_only=True)` alongside upgraded `harmonized-landsat-sentinel~=2.4.0` and `VCD43NRT~=1.6.0` packages.
2. **Rust PyO3 Security Upgrade ([GH #99](https://github.com/ECOSTRESS-Collection-3/ECOv003-L2T-STARS/issues/99) — Remaining Code Item):** Updates `pyo3` (and paired `numpy` crate) in `Cargo.toml` and `Cargo.lock` from `0.23` to `>= 0.29.0` to remediate three Dependabot security advisories (`GHSA-36hh-v3qg-5jq4`, `GHSA-chgr-c6px-7xpp`, `GHSA-pph8-gcv7-4qj5`).
3. **Collection 3 Documentation & Rust Algorithmic Documentation (Completed — Ready to Commit):** Synchronized `ECOv003_L2_STARS_ATBD.md` and `ECOv003_L2_STARS_User_Guide.md` (plus `.sh` / `make compile-documentation` XeLaTeX builds) with the 10-layer Collection 3 COG specification, JPSS `VNP09GA`/`VJ109GA`/`VJ209GA` inputs, and Rust fusion backend; added comprehensive module/item Rust doc comments across `src/lib.rs`, `src/kalman.rs`, `src/covariance.rs`, `src/sobol.rs`, and `src/spatial.rs` (`make test-rust` and `make test` passing).
4. **I&T Container Deployment & GEOS-5 FP Cache Purge ([GH #96](https://github.com/ECOSTRESS-Collection-3/ECOv003-L2T-STARS/issues/96) — Post-Merge Ops):** Deploys the `v1.20.0` wheel (incorporating the Rust default backend, `VCD43NRT` staging isolation, `granule_ID` posterior isolation, and downloader connection reuse) into `eco-level-2-3-4-application`, purges truncated `.nc4` files in `/runtime_ancillary/L2T_STARS_SOURCES/GEOS5FP_download/`, and re-queues failed I&T DAG tasks.

---

## 2. Operational Context & Release Timeline (`v1.0.1` – `v1.20.0`)

`ECOv003-L2T-STARS` produces daily 70 m gap-filled Normalized Difference Vegetation Index (`NDVI`) and broadband albedo (`albedo`) rasters with 1-sigma uncertainty (`*-UQ`), sensor bias (`*-bias`, `*-bias-UQ`), and 7-day HLS availability masks (`*-flag`) for every daytime ECOSTRESS `L2T_LSTE` tile overpass within the NASA JPL ECOSTRESS Science Data System (`ecostress-level-2-3-4`, `artifactory.jpl.nasa.gov:16001/gov/nasa/jpl/ecostress/sds/pge-v3/eco-level-2-3-4-application`).

### 2.1 Cross-Stack Operational Epochs

| Operational Epoch | Dates | `ECOv003-L2T-STARS` | Data Fusion Engine | Coarse VIIRS Source | Sister PGE (`ECOv003-L3T-L4T-JET`) |
| :--- | :--- | :--- | :--- | :--- | :--- |
| **Epoch 1: Initial C3 Port & Modularization** | Nov 2024 – Sep 2025 | `v1.0.1` – `v1.10.0` | Julia (`STARSDataFusion.jl`) | Suomi NPP (`VNP43NRT` / `VNP43IA4` / `VNP43MA3`) | `v1.0.1` – `v1.9.0` |
| **Epoch 1: C3 Forward-Processing Baseline** | Dec 2025 – Nov 2, 2026 | `v1.11.0` – `v1.12.1` | Julia `1.11.6` (isolated `GDAL_jll`) | Suomi NPP (`VNP43NRT`) | `v1.13.0` – `v1.18.0` |
| **Epoch 2: JPSS Cutover & Dependency Alignment** | Nov 11 – Nov 17, 2026 | `v1.13.0` – `v1.17.0` | Julia `1.11.6` | JPSS Multi-Mission (`VCD43NRT`) | `v1.19.0` – `v1.20.3` |
| **Epoch 2: Rust Fusion Core & I&T Hardening** | Nov 18 – Nov 24, 2026 | `v1.18.0` – `v1.19.0` | **Rust (`_stars_rust` default)** / Julia fallback | JPSS Multi-Mission (`VCD43NRT` + staging isolation) | `v1.21.0` – `v1.22.1` |
| **Epoch 2: Downloader Reuse, Docs & Security Release** | Dec 2026 *(In Progress)* | **`v1.20.0`** | **Rust (`_stars_rust`, documented, `pyo3 >= 0.29.0`)** | JPSS Multi-Mission (`VCD43NRT~=1.6.0`, scene-reused) | `v1.22.1+` |

### 2.2 Chronological Release History

* **Phase 1 — Collection 2 Port & Hybrid Python/Julia Prototype (`v1.0.1` – `v1.1.0`, Nov 2024 – Jun 2025):**
  * **`v1.0.1` (2024-11-12):** Duplicated from `ECOv002-L2T-STARS` as a monolithic 1,777-line `L2T_STARS.py` module bundling inline `BRDF/`, `LPDAAC/`, `VIIRS/`, `VNP43NRT/`, `daterange/`, `timer/`, and `exit_codes.py`.
  * **`v1.1.0` (2025-06-24):** Adopted `ECOv003-exit-codes` and `ECOv003-granules`; integrated `STARSDataFusion.jl` (`process_ECOSTRESS_data_fusion_distributed_bias.jl`) with bias, bias-UQ, and flag layers plus `threads=1` memory controls; decomposed `ECOv003_L2T_STARS.py` into single-responsibility modules; added the `ECOv003-DL` Collection 3 Downloader PGE (`ECOv003_DL.py`, `ECOv003_DL.xml`).
* **Phase 2 — Run-Config Standardization, Credentials & Upstream Extraction (`v1.2.0` – `v1.10.0`, Jul – Sep 2025):**
  * **`v1.2.0` – `v1.3.0`:** Added `--overwrite`, standardized XML parsing on `StaticAncillaryFileGroup`, replaced `pycksum` with pure-Python POSIX `cksum` for Python 3.12+, and added Earthdata `.netrc` / environment login (`login.py`).
  * **`v1.4.0` – `v1.6.1`:** Backported `DOWNSAMPLED_products` directory structure, upgraded to `harmonized-landsat-sentinel>=2.0.0` (`HLS2Connection`), standardized layer names to `NDVI-bias-UQ` / `albedo-bias-UQ`, and fixed `ECOv003-DL` entry points.
  * **`v1.7.0` – `v1.10.0`:** Stripped Conda `GDAL_DATA` / `GDAL_DRIVER_PATH` from Julia subprocesses, switched input loading to `ECOv003_granules.L2TLSTE`, adopted `L2TSTARS.generate_granule_name(...)`, wrote `StandardMetadata.BuildID`, and added same-day prior copying (`copy_prior_to_posterior`).
* **Phase 3 — Collection 3 Forward-Processing Baseline (`v1.11.0` – `v1.12.1`, Dec 2025 – Oct 2026):**
  * **`v1.11.0` (2025-12-02):** Hardened `os.environ.copy()` isolation for Julia subprocesses and implemented direct `ArchGDAL.create` GeoTIFF writing (`safe_write_geotiff`) to eliminate `RastersArchGDALExt` driver failures across the ~11-month Suomi NPP baseline.
  * **`v1.12.0` – `v1.12.1` (Oct 2026):** Added dual `ECOv003` / `ECOv002` `L2T_LSTE` support, populated `StandardMetadata.InputPointer`, and added `julia_environment.py`, `julia_smoke_test.jl`, and `ECOv003-L2T-STARS-install-julia` pinned to Julia `1.11.6`.
* **Phase 4 — November 2, 2026 Suomi NPP Decommissioning, JPSS Cutover & Rust Core (`v1.13.0` – `v1.19.0`, Nov 2026):**
  * **`v1.13.0` (2026-11-11):** Migrated coarse VIIRS inputs from decommissioned Suomi NPP `VNP43NRT` to multi-mission JPSS `VCD43NRT` (`mission_priority = ("SNPP", "JPSS1", "JPSS2")`, `fallback_mode=True`) and removed ~3,500 lines of legacy inline VIIRS/BRDF/LPDAAC modules.
  * **`v1.14.0` – `v1.16.0` (Nov 11–12, 2026):** Synchronized dependency pins (`GEOS5FP~=2.24.0`, `numpy~=2.5.4`, `pandas~=3.1.1`, `rasterio~=1.5.2`) and Python `3.12` compatibility with `ECOv003-L3T-L4T-JET`, introduced `smoke_test.py`, and added automatic `juliaup` bootstrapping (`install_julia.py`).
  * **`v1.17.0` (2026-11-17):** Implemented coarse outage resilience and deterministic exit-code mapping (`VIIRS_GIVEUP_DAYS = 4`, exit codes `14`–`17`) plus offline verification (`test_bundle/` and `test_julia_output.py`).
  * **`v1.18.0` (2026-11-18):** Replaced the Julia fusion hot loop with a compiled Rust/PyO3 extension (`_stars_rust`, `FUSION_BACKEND = "rust"` default), isolated `VCD43NRT_staging_directory` to prevent multi-worker collisions, and downgraded `LandFilter` skips from `[ERROR]` to `[INFO]`.
  * **`v1.19.0` (2026-11-24):** Isolated intermediate posterior directories per `granule_ID` (`#94`), captured and logged Julia `stdout`/`stderr` on non-zero exit (`#95`), recorded `StandardMetadata.PGEVersion`, consolidated CLI entry points (`build_parser`, `main`), aligned `Dockerfile` with `mambaorg/micromamba:ubuntu24.04` (`libgdal-netcdf`, `libgdal-hdf5`), and expanded build-time GDAL/contract smoke tests.
* **Phase 5 — Downloader Connection Reuse, C3 Documentation, `pyo3` Security Bump & I&T Rollout (`v1.20.0`, Dec 2026, In Progress):**
  * **`v1.20.0` (Branch `fixing_downloader`):**
    * **Completed:** Scene-level reuse of `SentinelTileGrid`, `HLS2Connection`, and `VCD43NRT` across all tiles in `ECOv003_DL` / `L2T_STARS` with unit tests in `tests/test_ECOv003_DL.py` (`#100`).
    * **Completed (Uncommitted on `fixing_downloader`):** Updated Collection 3 ATBD (`documentation/ECOv003_L2_STARS_ATBD.md` / `.pdf`) and User Guide (`documentation/ECOv003_L2_STARS_User_Guide.md` / `.pdf`), hardened `.sh` PDF render scripts, and added full Rust doc comments across `src/*.rs` (`make test-rust` and `make test` verified: 100 passed, 0 failed).
    * **Remaining:** Upgrade `pyo3` and `numpy` crates in `Cargo.toml` / `Cargo.lock` to `>= 0.29.0` (`#99`), merge to `main`, tag `v1.20.0`, deploy to I&T container, and purge truncated GEOS-5 FP `.nc4` files (`#96`).

---

## 3. Tasks & Technical Explanations for `v1.20.0`

### 3.1 Task 1: Eliminate Per-Tile Redundant Client Initializations & Shared-Directory Scans ([GH #100](https://github.com/ECOSTRESS-Collection-3/ECOv003-L2T-STARS/issues/100)) — *Code & Unit Tests Complete*

#### Problem & Root Cause
Once `v1.18.0`/`v1.19.0` eliminated the Julia fusion compute bottleneck and `VCD43NRT` worker collisions, Collection 3 forward and reprocessing downloader runs (`ECOv003_DL`) still degraded from **~45 minutes to ~3 hours per scene** (~4.5 minutes of overhead per tile across ~32 tiles/scene) and stalled when ~100 downloader tasks ran concurrently:

1. **Per-Tile Client Re-Initialization & Shared Storage Metadata Bottleneck (~4.5 min/tile):**
   * In `ECOv003_L2T_STARS/ECOv003_DL.py`, the tile loop instantiated `SentinelTileGrid(target_resolution=70)` on every iteration and invoked `L2T_STARS(..., sources_only=True)` sequentially for each of the ~32 tiles in a scene.
   * Inside `ECOv003_L2T_STARS/L2T_STARS.py`, each call instantiated fresh `HLS2Connection(...)` and `VCD43NRT(...)` objects.
   * Because `HLS_download_directory` (`<sources_directory>/HLS2_download`) is a persistent shared directory accumulating files across all processed dates, `HLS2Connection.__init__()` ran `_cleanup_orphaned_temp_files()`, executing **two full recursive `glob` walks** (`**/*.tmp` and `**/*.tmp.*`) across the entire `HLS_download` directory tree **once per tile** (32 times per scene). On shared cluster storage (NFS/GPFS/Lustre) with 50+ accumulated dates, dozens of concurrent workers saturated filesystem metadata IOPS before CMR queries even started.
2. **Concurrent Connection / Rate-Limit Saturation (~100 Tasks):**
   * When ~100 downloader tasks ran concurrently across forward and reprocessing streams, repeated outbound CMR session initializations and LP DAAC / Earthdata downloads saturated the ~100-connection per-IP limit on remote endpoints, causing active tasks to stall.

#### Implementation & Verification Status
* [x] **Inject & Reuse Connections in `ECOv003_L2T_STARS/L2T_STARS.py`:**
  * Added optional keyword arguments `HLS_connection: HLS2Connection = None` and `VCD43NRT_connection: VCD43NRT = None` to `L2T_STARS()`, instantiating new connections only when `None`.
* [x] **Hoist Grid & Lazily Reuse Connections Across Tiles in `ECOv003_L2T_STARS/ECOv003_DL.py`:**
  * Hoisted `SentinelTileGrid(target_resolution=TARGET_RESOLUTION)` before the tile loop and lazily initialized `HLS_connection` and `VCD43NRT_connection` once on the first land tile (zero remote connections on ocean-only scenes).
* [x] **Verify Upstream Package Pins (`pyproject.toml`):**
  * Confirmed `"harmonized-landsat-sentinel~=2.4.0"` and `"VCD43NRT~=1.6.0"` are pinned and active in the build environment.
* [x] **Add Unit Tests (`tests/test_ECOv003_DL.py`):**
  * Verified `test_ecov003_dl_reuses_grid_and_connections_across_scene_tiles`, `test_ecov003_dl_ocean_only_scene_makes_zero_remote_connections`, and `test_l2t_stars_reuses_injected_connections_without_reinstantiating` all pass under `make test`.
* [ ] **Operational / LP DAAC Follow-Up:**
  * Confirm with LP DAAC / CMR whether the per-IP concurrent connection limit (raised to 100 in Nov 2024) can be increased to 250, and throttle scheduler concurrency below the active limit during initial reprocessing catch-up.

---

### 3.2 Task 2: Collection 3 Documentation & Rust Algorithmic Code Documentation — *Completed (Pending Git Commit)*

#### Summary of Completed Changes
* [x] **Update `documentation/ECOv003_L2_STARS_ATBD.md` & Render `ECOv003_L2_STARS_ATBD.pdf` (18 pages):**
  * Updated release date (`December 4, 2026`), JPSS multi-mission inputs (`VNP09GA / VJ109GA / VJ209GA`), MGRS coarse grid alignments (`490 m` NDVI / `980 m` albedo), 10-layer metadata specifications (`NDVI-flag` and `albedo-flag` `Int32` indicators, `-9999` nodata), ZSTD-compressed COG `.zip` granule naming (`ECOv003_L2T_STARS_{TILE}_{YYYYMMDD}_{CC}.zip`), and XeLaTeX math formatting.
* [x] **Update `documentation/ECOv003_L2_STARS_User_Guide.md` & Render `ECOv003_L2_STARS_User_Guide.pdf` (18 pages):**
  * Expanded **Table 2** from 8 to 10 layers with native grid dimensions (`1,568 × 1,568` at 70 m; `224 × 224` at 490 m; `112 × 112` at 980 m), replaced outdated `cloud`/`water` mask claims with `NDVI-flag`/`albedo-flag` and upstream `Fmask` + coincident `L2T_LSTE` masking guidance, updated Collection 3 ZIP/COG naming and PNG/JSON/XML components, and added a Python `rioxarray`/`zip://` processing workflow.
* [x] **Harden Documentation Build Scripts (`documentation/*.sh`):**
  * Added `cd "$(dirname "$0")" || exit 1` and exit-code verification to `ECOv003_L2_STARS_User_Guide.sh` and `ECOv003_L2_STARS_ATBD.sh` so `make compile-documentation` executes reliably from any working directory.
* [x] **Document Rust STARS Fusion Modules (`src/*.rs`):**
  * Added module-level (`//!`) and item-level (`///`) Rust doc comments linking the implementation directly to the ATBD equations across `src/lib.rs` (PyO3 FFI boundary & GIL release), `src/kalman.rs` (moving-window state-space Kalman filter predict/update equations `(1a)`–`(6)`), `src/covariance.rs` ($N_{\text{eff}}$ Matérn scaling, temporal first-difference $\tau_i^2$ estimator, and exponential GP kernel), `src/sobol.rs` (Antonov–Saleev Gray-code 2D Sobol QMC background BAU subsampling), and `src/spatial.rs` (1-based MGRS indexing and half-open interval clipping).
  * Verified via `make test-rust` (`cargo fmt -- --check`, `cargo clippy --locked --all-targets -- -D warnings`, `cargo test --locked --release`) and `make test` (`100 passed, 7 skipped`).
* [ ] **Commit Documentation & Rust Doc Comments to `fixing_downloader`:**
  * Stage and commit `documentation/` and `src/*.rs` prior to or alongside the `pyo3` version bump.

---

### 3.3 Task 3: Security Upgrade of `pyo3` in `Cargo.toml` / `Cargo.lock` ([GH #99](https://github.com/ECOSTRESS-Collection-3/ECOv003-L2T-STARS/issues/99)) — *Next Up*

#### Problem & Root Cause
GitHub Dependabot flagged three security vulnerabilities in `Cargo.lock` where `pyo3` is currently pinned to `0.23` (`>= 0.1.0, < 0.24.1`):

| Advisory ID | Severity | Description | Patched Version |
| :--- | :--- | :--- | :--- |
| [GHSA-36hh-v3qg-5jq4](https://github.com/advisories/GHSA-36hh-v3qg-5jq4) | High | Out-of-bounds read in `nth` and `nth_back` for `PyList` and `PyTuple` iterators | `>= 0.29.0` |
| [GHSA-chgr-c6px-7xpp](https://github.com/advisories/GHSA-chgr-c6px-7xpp) | Moderate | Race condition / thread-safety issue in `PyCFunction::new_closure` | `>= 0.29.0` |
| [GHSA-pph8-gcv7-4qj5](https://github.com/advisories/GHSA-pph8-gcv7-4qj5) | Low | Buffer overflow / out-of-bounds read risk in `PyString::from_object` | `>= 0.24.1` |

#### Required Implementation & Action Items
* [ ] **Inspect Dependency Tree & Update `Cargo.toml`:**
  * Run `cargo tree -i pyo3` to confirm direct (`pyo3`) and paired (`numpy` / `rust-numpy`) crate dependents.
  * Update `pyo3` to `"0.29"` (with `features = ["abi3-py311"]`) and `numpy` to `"0.29"` in `Cargo.toml` so both crates share the exact same `pyo3` minor version.
* [ ] **Verify PyO3 `0.29` API Compatibility in `src/lib.rs`:**
  * Confirm `py.detach(...)` and `PyArray2::from_owned_array(py, ...)` compile cleanly without deprecation warnings under `cargo clippy --locked --all-targets -- -D warnings`.
* [ ] **Regenerate `Cargo.lock` & Verify Build/Tests:**
  * Run `cargo update`, `make test-rust` (`cargo fmt -- --check`, `cargo clippy --locked --all-targets -- -D warnings`, `cargo test --locked --release`), `make install`, and `make test`.
  * Commit `Cargo.toml` and `Cargo.lock`, then verify GitHub Dependabot clears all 3 alerts upon merge.

---

### 3.4 Task 4: I&T Container Deployment & Truncated GEOS-5 FP Cache Purge ([GH #96](https://github.com/ECOSTRESS-Collection-3/ECOv003-L2T-STARS/issues/96))

#### Problem & Root Cause
Triage of 807 logs from I&T DAG run `EcostressDAG_Col3.46000.0802.20261116T001911117` showed 755 errors and 8,436 warnings caused by:
1. Running a pre-`v1.18.0` `ECOv003-L2T-STARS` wheel in the I&T container (causing 36 legacy Julia exit code 1 failures, 2 `VCD43NRT` `NBAR_I1.temp.tif` worker collisions + 576 stale-directory warnings, 2 concurrent posterior cleanup `OSError`s, and 70 non-land `LandFilter` skips logged as `[ERROR]`).
2. Transient `portal.nccs.nasa.gov` dropouts (`SSLEOFError`, `Errno 101`, HTTP `503`, `IncompleteRead`) leaving behind truncated, unreadable `.nc4` files in `/runtime_ancillary/L2T_STARS_SOURCES/GEOS5FP_download/`.

#### Required Implementation & Action Items
* [ ] **Release & Publish `ECOv003-L2T-STARS v1.20.0`:**
  * Merge `fixing_downloader` into `main`, tag `v1.20.0`, and verify `.github/workflows/rust-wheels.yml` builds and publishes `abi3-py311` wheels for Linux, macOS, and Windows.
* [ ] **Rebuild I&T Container Image:**
  * Update `eco-level-2-3-4-application` to install `ECOv003-L2T-STARS>=1.20.0` and `ECOv003-L3T-L4T-JET>=1.22.1`, confirming `ECOv003-L2T-STARS test` passes during image build.
* [ ] **Purge Corrupted GEOS-5 FP `.nc4` Files on Shared Storage:**
  * Scan `/runtime_ancillary/L2T_STARS_SOURCES/GEOS5FP_download/` (e.g., `GEOS.fp.asm.tavg3_2d_aer_Nx.20260809_0730.V01.nc4` and any `.nc4` failing `netCDF4.Dataset` / `h5py.File` open or zero-byte check) and delete truncated files so `GEOS5FP` re-downloads clean granules.
* [ ] **Re-Queue Failed I&T DAG Tasks:**
  * Re-drive failed tasks from `EcostressDAG_Col3.46000.0802.20261116T001911117` once the `v1.20.0` container is active and `portal.nccs.nasa.gov` / CMR (`504 Gateway Time-out`) are healthy.

---

## 4. Reference Architecture: Exit-Code Contract & Rust Fusion Verification

### 4.1 Locked Exit-Code Translation Matrix (`ECOv003-L2T-STARS` $\rightarrow$ `VCD43NRT`)

*(Note: `AuxiliaryDownloadFailed` does not exist in `ECOv003_exit_codes`; `DownloadFailed` is the canonical exception for exit code `16`.)*

| Failure / Exception | Prefetch (`retrieve_STARS_sources.py`) | Per-Date Loop (`generate_STARS_inputs.py`) | Post-Window Check (`generate_STARS_inputs.py`) | Top-Level PGE (`L2T_STARS.py`) | Exit Code |
| :--- | :--- | :--- | :--- | :--- | :---: |
| `VCD43NRT.exceptions.CMRServerUnreachable` | Propagates immediately | **Re-raise immediately** | — | `AUXILIARY_SERVER_UNREACHABLE` | **`14`** |
| `VCD43NRT.exceptions.VIIRSUnavailableError` | **Catch, warn, defer to window check** | Catch, warn, record in `missing_coarse_dates` | Missing $\le$ `VIIRS_GIVEUP_DAYS` (4d) $\rightarrow$ `AuxiliaryLatency` (`15`); else `available_count == 0` $\rightarrow$ `DownloadFailed` (`16`) | `AUXILIARY_LATENCY` / `DOWNLOAD_FAILED` | **`15`** or **`16`** |
| `VCD43NRT.exceptions.DownloadFailed` *(incl. `AuxiliaryDownloadFailed`)* / `HLSDownloadFailed` | Propagates immediately | Catch, log, record in `missing_coarse_dates` | Missing $\le$ `VIIRS_GIVEUP_DAYS` (4d) $\rightarrow$ `AuxiliaryLatency` (`15`); else `available_count == 0` $\rightarrow$ `DownloadFailed` (`16`) | `DOWNLOAD_FAILED` / `AUXILIARY_LATENCY` | **`16`** *(or **`15`**)* |
| `VCD43NRT.exceptions.BRDFRetrievalFailed` | — | Catch, warn, record in `missing_coarse_dates` | Missing $\le$ `VIIRS_GIVEUP_DAYS` (4d) $\rightarrow$ `AuxiliaryLatency` (`15`); else `available_count == 0` $\rightarrow$ `DownloadFailed` (`16`) | `DOWNLOAD_FAILED` / `AUXILIARY_LATENCY` | **`16`** *(or **`15`**)* |
| Subprocess exits non-zero (`result.returncode != 0`) | — | — | — | Logs `stderr` tail, raises `RuntimeError` $\rightarrow$ `UNCLASSIFIED_FAILURE_EXIT_CODE` | **`1`** |
| Missing posterior GeoTIFF before `Raster.open()` | — | — | — | Raises `BlankOutput` (`process_STARS_product.py`) | **`17`** |

### 4.2 Rust Fusion Kernel Benchmarks & Bitwise Parity (`11SPS` Tile, 8 Workers)

| Round / Cycle | Backend & Key Engineering Changes | NDVI Time | Albedo Time | Total Wall Time | NDVI Mean RMSE | Albedo Mean RMSE | Pixels $\le 10^{-5}$ |
| :--- | :--- | :---: | :---: | :---: | :---: | :---: | :---: |
| **Julia Round 1** | Baseline `STARSDataFusion.jl` + I/O cache (`26.68s` worker startup) | `88.02s` | `79.95s` | `188.00s` | `1.89e-09` | `9.19e-10` | `100.00%` |
| **Julia Round 4** | Pruned inline Julia + `SobolSeq` + full propagation + `s = dd/range` | `62.90s` | `53.30s` | `125.00s` | `1.89e-09` | `9.19e-10` | `100.00%` |
| **Rust Cycle 4** | **Pure Rust (`faer` SIMD + `Sobol.jl` `s=2, a=0, m=[1, 3]` + `abi3-py311`)** | **`59.02s`** | **`52.15s`** | **`112.12s`** | **`1.89e-09`** | **`9.19e-10`** | **`100.00%`** |

### 4.3 Master I&T Triage & Resolution Matrix (`EcostressDAG_Col3.46000.0802.20261116T001911117`)

| Tracking / Log ID | Severity | Component / Signature | Status & Resolution |
| :--- | :--- | :--- | :--- |
| **[GH #94](https://github.com/ECOSTRESS-Collection-3/ECOv003-L2T-STARS/issues/94)** (Log `#12`) | `ERROR` (Bug) | `OSError: raster file not found` on shared `L2T_STARS_MODEL/<TILE>/<DATE>/` during concurrent `REMOVE_POSTERIOR = True` cleanup (2 logs, tile `31UDT`) | **Fixed in `v1.19.0`** — Scoped intermediate posteriors under `model_directory/<tile>/<date_UTC>/<granule_ID>` (`process_STARS_product.py`). |
| **[GH #95](https://github.com/ECOSTRESS-Collection-3/ECOv003-L2T-STARS/issues/95)** (Log `#3`) | `ERROR` (Logging) | `RuntimeError: Julia data fusion failed for NDVI at tile <TILE> with exit code 1` without stderr traceback in PGE log (36 logs) | **Fixed in `v1.18.0` / `v1.19.0`** — Rust default backend (`FUSION_BACKEND = "rust"`) + captured/logged Julia `stdout`/`stderr` tail on failure. |
| **[GH #96](https://github.com/ECOSTRESS-Collection-3/ECOv003-L2T-STARS/issues/96)** (Logs `#11, #19, #22, #24, #30, #31`) | `ERROR` / `WARNING` | `VCD43NRT` multi-worker collisions (`NBAR_I1.temp.tif` `FileNotFoundError`, 2 errors; stale directory warnings, 576 warnings) | **Fixed in `v1.18.0`** (`VCD43NRT_staging_directory` + `fallback_mode=True`); deploying in `v1.20.0` container. |
| **[GH #96](https://github.com/ECOSTRESS-Collection-3/ECOv003-L2T-STARS/issues/96)** (Log `#2`) | `INFO` | `Sentinel tile <TILE> is not on land. Skipping processing.` logged at `[ERROR]` in pre-`v1.18.0` builds (70 logs) | **Fixed in `v1.18.0`** (logged at `[INFO]`, exit code `11`); deploying in `v1.20.0` container. |
| **[GH #96](https://github.com/ECOSTRESS-Collection-3/ECOv003-L2T-STARS/issues/96)** (Logs `#1, #5–#10, #13–#18, #27, #35–#51`) | `ERROR` / `WARNING` | `portal.nccs.nasa.gov` dropouts (`SSLEOFError`, `Errno 101`, `503`, `IncompleteRead`) leaving truncated `.nc4` files in `GEOS5FP_download/`, plus CMR `504 Gateway Time-out` | **Handled (Exit Codes `14`–`16`)** — Deploy `v1.20.0` container, purge truncated `.nc4` files in `/runtime_ancillary/L2T_STARS_SOURCES/GEOS5FP_download/`, and re-drive failed tasks. |
| **[GH #99](https://github.com/ECOSTRESS-Collection-3/ECOv003-L2T-STARS/issues/99)** | Security | 3 Dependabot advisories (`GHSA-36hh-v3qg-5jq4`, `GHSA-chgr-c6px-7xpp`, `GHSA-pph8-gcv7-4qj5`) in `pyo3 < 0.24.1` | **Targeted for `v1.20.0`** — Upgrade `pyo3` & `numpy` crates to `>= 0.29.0` in `Cargo.toml` / `Cargo.lock`. |
| **[GH #100](https://github.com/ECOSTRESS-Collection-3/ECOv003-L2T-STARS/issues/100)** | Performance | ~4.5 min/tile overhead (~3 hrs/scene) and ~100-task concurrency stalls from per-tile `HLS2Connection` / `VCD43NRT` re-initialization and shared-dir recursive `**/*.tmp` scans | **Implemented on `fixing_downloader`** — Reuse `SentinelTileGrid`, `HLS2Connection`, and `VCD43NRT` across tiles in `ECOv003_DL` / `L2T_STARS` (`tests/test_ECOv003_DL.py` passing). |
| **[JET #88](https://github.com/ECOSTRESS-Collection-3/ECOv003-L3T-L4T-JET/issues/88)** (Logs `#4, #32–#34`) | Downstream | `JET3` deprecated `GEOS5FPConnection.wind_speed` / `Td_C` calls (`32TPS`, `32TPT`) and `.netrc` warnings | **Fixed in `JET3 v3.1.1` / `ECOv003-L3T-L4T-JET v1.22.1`**; awaiting container rebuild in `ecostress-level-2-3-4`. |