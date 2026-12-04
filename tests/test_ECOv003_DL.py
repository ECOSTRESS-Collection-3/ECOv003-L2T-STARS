import importlib
import sys
from datetime import datetime
from pathlib import Path
from types import SimpleNamespace
from unittest.mock import Mock, patch

import pandas as pd


def _ensure_dependencies():
    for real_mod in (
        "ECOv003_exit_codes",
        "VCD43NRT",
        "VCD43NRT.exceptions",
        "harmonized_landsat_sentinel",
    ):
        if isinstance(sys.modules.get(real_mod), Mock):
            del sys.modules[real_mod]

    import ECOv003_exit_codes  # noqa: F401
    import VCD43NRT  # noqa: F401
    import VCD43NRT.exceptions  # noqa: F401
    import harmonized_landsat_sentinel  # noqa: F401

    for module_name in [
        "ECOv002_CMR",
        "ECOv002_granules",
        "ECOv003_granules",
        "GEOS5FP",
        "modland",
        "sentinel_tiles",
        "earthaccess",
        "colored_logging",
        "untangle",
    ]:
        if module_name not in sys.modules:
            sys.modules[module_name] = Mock()


_ensure_dependencies()

from ECOv003_exit_codes import SUCCESS_EXIT_CODE

importlib.import_module("ECOv003_L2T_STARS.L2T_STARS")
importlib.import_module("ECOv003_L2T_STARS.ECOv003_DL")

l2t_mod = importlib.reload(sys.modules["ECOv003_L2T_STARS.L2T_STARS"])
dl_mod = importlib.reload(sys.modules["ECOv003_L2T_STARS.ECOv003_DL"])


def _make_dl_config(tmp_path: Path, lste_filenames: list[str]):
    return SimpleNamespace(
        working_directory=str(tmp_path / "work"),
        L2G_LSTE_filename=str(tmp_path / "ECOv003_L2G_LSTE_46862_004_20261010T142849_0700_01.h5"),
        L2T_LSTE_filenames=lste_filenames,
        L2T_STARS_sources_directory=str(tmp_path / "sources"),
        L2T_STARS_indices_directory=str(tmp_path / "indices"),
        L2T_STARS_model_directory=str(tmp_path / "model"),
        orbit=46862,
        scene=4,
        product_counter=1,
        time_UTC=datetime(2026, 10, 10, 14, 28, 49),
        PGE_name="DOWNLOADER",
        PGE_version="1.20.0",
    )


def test_ecov003_dl_reuses_grid_and_connections_across_scene_tiles(tmp_path: Path):
    """GH #100: SentinelTileGrid, HLS2Connection, and VCD43NRT are instantiated once per scene."""
    lste_files = [
        str(tmp_path / "ECOv003_L2T_LSTE_46862_004_11SPS_20261010T142849_0700_01.zip"),
        str(tmp_path / "ECOv003_L2T_LSTE_46862_004_11SQS_20261010T142849_0700_01.zip"),
        str(tmp_path / "ECOv003_L2T_LSTE_46862_004_11SPS_OCEAN_20261010T142849_0700_01.zip"),
    ]
    tile_map = {
        lste_files[0]: "11SPS",
        lste_files[1]: "11SQS",
        lste_files[2]: "11OCN",
    }

    dl_config = _make_dl_config(tmp_path, lste_files)
    mock_grid = Mock()
    mock_grid.land.side_effect = lambda tile: tile != "11OCN"

    mock_hls = Mock(name="shared_hls_connection")
    mock_vcd = Mock(name="shared_vcd_connection")
    captured_calls = []

    def fake_l2t_stars(**kwargs):
        captured_calls.append(kwargs)
        return SUCCESS_EXIT_CODE

    with (
        patch.object(dl_mod, "ECOv003DLConfig", return_value=dl_config),
        patch.object(dl_mod, "L2TLSTE", side_effect=lambda fn: SimpleNamespace(tile=tile_map[fn])),
        patch.object(dl_mod, "SentinelTileGrid", return_value=mock_grid) as mock_grid_cls,
        patch.object(dl_mod, "HLS2Connection", return_value=mock_hls) as mock_hls_cls,
        patch.object(dl_mod, "VCD43NRT", return_value=mock_vcd) as mock_vcd_cls,
        patch.object(dl_mod, "generate_L2T_STARS_runconfig", side_effect=lambda **kw: f"/tmp/{kw['tile']}.xml"),
        patch.object(dl_mod, "L2T_STARS", side_effect=fake_l2t_stars),
    ):
        exit_code = dl_mod.ECOv003_DL("dummy_dl.xml")

    assert exit_code == SUCCESS_EXIT_CODE
    mock_grid_cls.assert_called_once_with(target_resolution=70)
    mock_hls_cls.assert_called_once()
    mock_vcd_cls.assert_called_once()
    assert len(captured_calls) == 2
    for call_kwargs in captured_calls:
        assert call_kwargs["sources_only"] is True
        assert call_kwargs["HLS_connection"] is mock_hls
        assert call_kwargs["VCD43NRT_connection"] is mock_vcd


def test_ecov003_dl_ocean_only_scene_makes_zero_remote_connections(tmp_path: Path):
    """GH #100: Scenes with no land tiles do not initialize HLS2Connection or VCD43NRT."""
    lste_files = [
        str(tmp_path / "ECOv003_L2T_LSTE_46862_004_11OCN_20261010T142849_0700_01.zip"),
    ]
    dl_config = _make_dl_config(tmp_path, lste_files)
    mock_grid = Mock()
    mock_grid.land.return_value = False

    with (
        patch.object(dl_mod, "ECOv003DLConfig", return_value=dl_config),
        patch.object(dl_mod, "L2TLSTE", return_value=SimpleNamespace(tile="11OCN")),
        patch.object(dl_mod, "SentinelTileGrid", return_value=mock_grid) as mock_grid_cls,
        patch.object(dl_mod, "HLS2Connection") as mock_hls_cls,
        patch.object(dl_mod, "VCD43NRT") as mock_vcd_cls,
        patch.object(dl_mod, "L2T_STARS") as mock_l2t_stars,
    ):
        exit_code = dl_mod.ECOv003_DL("dummy_dl.xml")

    assert exit_code == SUCCESS_EXIT_CODE
    mock_grid_cls.assert_called_once_with(target_resolution=70)
    mock_hls_cls.assert_not_called()
    mock_vcd_cls.assert_not_called()
    mock_l2t_stars.assert_not_called()


def test_l2t_stars_reuses_injected_connections_without_reinstantiating(tmp_path: Path):
    """GH #100: L2T_STARS uses injected HLS_connection and VCD43NRT_connection when provided."""
    tile = "11SPS"
    lste_path = tmp_path / f"ECOv003_L2T_LSTE_46862_004_{tile}_20261010T142849_0700_01.zip"
    lste_path.touch()

    rc = SimpleNamespace(
        working_directory=str(tmp_path / "work"),
        granule_ID=f"ECOv003_L2T_STARS_46862_004_{tile}_20261010T142849_0700_01",
        L2T_STARS_granule_directory=str(tmp_path / "output" / "granule"),
        L2T_STARS_zip_filename=str(tmp_path / "output" / "granule.zip"),
        L2T_STARS_browse_filename=str(tmp_path / "output" / "granule.png"),
        sources_directory=str(tmp_path / "sources"),
        indices_directory=str(tmp_path / "indices"),
        model_directory=str(tmp_path / "model"),
        output_directory=str(tmp_path / "output"),
        tile=tile,
        build="0700",
        product_counter=1,
        L2T_LSTE_filename=str(lste_path),
        L2T_STARS_prior_filename=None,
    )

    dt = datetime(2026, 10, 10, 14, 28, 49)
    granule = SimpleNamespace(
        tile=tile,
        time_UTC=dt,
        date_UTC=dt.date(),
        geometry=Mock(),
        metadata_dict={"StandardMetadata": {}, "ProductMetadata": {}},
    )

    injected_hls = Mock(name="injected_hls")
    injected_hls.listing.return_value = pd.DataFrame(
        {"date_UTC": ["2026-10-10"], "sentinel": [None], "landsat": [None]}
    )
    injected_vcd = Mock(name="injected_vcd")

    with (
        patch.object(l2t_mod, "L2TSTARSConfig", return_value=rc),
        patch.object(l2t_mod, "L2TLSTE", return_value=granule),
        patch.object(l2t_mod.sentinel_tiles, "land", return_value=True),
        patch.object(l2t_mod, "HLS2Connection") as mock_hls_cls,
        patch.object(l2t_mod, "VCD43NRT") as mock_vcd_cls,
        patch.object(l2t_mod, "retrieve_STARS_sources") as mock_retrieve,
        patch.object(l2t_mod, "generate_STARS_inputs") as mock_generate,
    ):
        exit_code = l2t_mod.L2T_STARS(
            runconfig_filename="dummy.xml",
            sources_only=True,
            HLS_connection=injected_hls,
            VCD43NRT_connection=injected_vcd,
        )

    assert exit_code == SUCCESS_EXIT_CODE
    mock_hls_cls.assert_not_called()
    mock_vcd_cls.assert_not_called()
    assert mock_retrieve.call_args.kwargs["HLS_connection"] is injected_hls
    assert mock_retrieve.call_args.kwargs["VCD43NRT_connection"] is injected_vcd
    assert mock_generate.call_args.kwargs["HLS_connection"] is injected_hls
    assert mock_generate.call_args.kwargs["NDVI_VCD43NRT_connection"] is injected_vcd
    assert mock_generate.call_args.kwargs["albedo_VCD43NRT_connection"] is injected_vcd
