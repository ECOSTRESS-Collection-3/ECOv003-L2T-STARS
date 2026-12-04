#!/usr/bin/env fish

set -l repo "ECOSTRESS-Collection-3/ECOv003-L2T-STARS"
set -l title "Eliminate per-tile redundant client initializations and shared-directory recursive scans in ECOv003_DL / L2T_STARS"
set -l body_file (mktemp /tmp/gh-issue-body.XXXXXX.md)

printf '%s\n' \
'## Summary' \
'' \
'During Collection 3 forward and reprocessing runs, downloader jobs (`ECOv003_DL`) and `L2T_STARS` runs have degraded from ~45 minutes to ~3 hours per scene (~4.5 minutes of overhead per tile across ~32 tiles/scene), and jobs stall when ~100 downloader tasks run concurrently.' \
'' \
'## Root Cause Analysis' \
'' \
'### 1. Per-Tile Re-initialization & Shared Filesystem Metadata Bottleneck (~4.5 min/tile)' \
'In `ECOv003_L2T_STARS/ECOv003_DL.py`, the downloader iterates sequentially over every `L2T_LSTE` tile in a scene (~32 tiles) and invokes `L2T_STARS(..., sources_only=True)` for each tile:' \
'' \
'```python' \
'for L2T_LSTE_filename in L2T_LSTE_filenames:' \
'    L2T_LSTE_granule = L2TLSTE(L2T_LSTE_filename)' \
'    tile = L2T_LSTE_granule.tile' \
'    sentinel_tiles = SentinelTileGrid(target_resolution=70)' \
'    ...' \
'    exit_code = L2T_STARS(' \
'        runconfig_filename=L2T_STARS_runconfig_filename,' \
'        sources_only=True' \
'    )' \
'```' \
'' \
'Inside `L2T_STARS()` (`ECOv003_L2T_STARS/L2T_STARS.py`), every single tile call instantiates fresh connection and grid objects:' \
'- `HLS2Connection(working_directory=..., download_directory=HLS_download_directory, ...)`' \
'- `VCD43NRT(...)`' \
'- `SentinelTileGrid(target_resolution=70)` (in `ECOv003_DL.py` inside the loop)' \
'' \
'Because `HLS_download_directory` (`<sources_directory>/HLS2_download`) is a shared, persistent directory accumulating files across all processed dates, `HLS2Connection.__init__()` triggers `_cleanup_orphaned_temp_files()`, which performs **two full recursive `glob` walks** (`**/*.tmp` and `**/*.tmp.*`) across the entire `HLS2_download` directory tree **once per tile** (32 times per scene). On shared cluster storage (NFS/GPFS/Lustre), as dates accumulate in `HLS2_download` (e.g., 50+ dates), these repeated recursive metadata scans across dozens of concurrent workers create severe I/O latency before CMR searches even begin.' \
'' \
'### 2. Concurrent Connection / Rate-Limit Saturation (~100 Tasks)' \
'When ~100 downloader tasks execute concurrently across forward and reprocessing streams, simultaneous outbound CMR queries (`HLS2Connection`, `VCD43NRT`) and LP DAAC / Earthdata downloads saturate the ~100-connection IP limit on the remote endpoints, causing all active tasks to hang/stall.' \
'' \
'## Proposed Changes' \
'' \
'1. **Reuse Connections & Grid Instances Across Tiles in `ECOv003_DL` / `L2T_STARS`:**' \
'   - Instantiate `SentinelTileGrid(target_resolution=70)` once before the tile loop in `ECOv003_DL.py`.' \
'   - Allow `L2T_STARS()` to accept optional pre-initialized `HLS_connection` and `VCD43NRT_connection` instances (or reuse them across tiles within `ECOv003_DL`) so connection setup and CMR/Earthdata initialization happen once per scene job rather than ~32 times per scene.' \
'2. **Coordinate Upstream `harmonized_landsat_sentinel` (`HLS2Connection`) Fix:**' \
'   - Avoid running global recursive `glob(..., recursive=True)` scans over the shared `HLS2_download` root inside `HLS2Connection.__init__()`.' \
'   - Scope temp-file cleanup strictly to the active `(tile, date)` subdirectory or use a per-worker staging directory (mirroring `VCD43NRT_staging_directory`) with atomic renames.' \
'3. **Operational / LP DAAC Follow-Up:**' \
'   - Confirm with LP DAAC / CMR whether the per-IP concurrent connection limit (previously increased to 100 in Nov 2024) can be raised to 250, and throttle scheduler job concurrency below the active limit until the filesystem scan fix is deployed.' \
'' \
'## Acceptance Criteria' \
'' \
'- [ ] `SentinelTileGrid`, `HLS2Connection`, and `VCD43NRT` are instantiated once per `ECOv003_DL` scene run rather than repeatedly inside the per-tile loop.' \
'- [ ] `L2T_STARS` supports optional injected `HLS_connection` and `VCD43NRT_connection` arguments while preserving existing standalone CLI/API behavior.' \
'- [ ] Per-tile initialization overhead remains constant regardless of the number of historical dates present in `HLS2_download`.' \
'- [ ] Unit tests cover connection reuse in `ECOv003_DL` and `L2T_STARS`.' > $body_file

gh issue create \
    --repo "$repo" \
    --title "$title" \
    --body-file "$body_file"

set -l exit_status $status
rm -f $body_file
exit $exit_status