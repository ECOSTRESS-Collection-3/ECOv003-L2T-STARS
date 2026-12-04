import logging
import socket
import sys
from datetime import datetime
from os import makedirs
from os.path import join, abspath, dirname, expanduser, exists, splitext, basename
from shutil import which
from typing import List
from uuid import uuid4
from dateutil import parser
import colored_logging as cl
import argparse

from sentinel_tiles import SentinelTileGrid
from harmonized_landsat_sentinel import HLS2Connection, CMRServerUnreachable, CMR_SEARCH_URL
from VCD43NRT import VCD43NRT
from VCD43NRT.exceptions import CMRServerUnreachable as VCD43NRTCMRServerUnreachable

from ECOv003_granules import L2TLSTE
from ECOv003_exit_codes import *

from .constants import *
from .generate_L2T_STARS_runconfig import generate_L2T_STARS_runconfig
from .runconfig import ECOSTRESSRunConfig, read_runconfig
from .L2T_STARS import L2T_STARS

from .version import __version__

logger = logging.getLogger(__name__)

ECOv003_DL_TEMPLATE = join(abspath(dirname(__file__)), "ECOv003_DL.xml")
BUILD = "0700"


def generate_downloader_runconfig(
        L2G_LSTE_filename: str,
        L2T_LSTE_filenames: List[str],
        orbit: int = None,
        scene: int = None,
        working_directory: str = None,
        L2T_STARS_sources_directory: str = None,
        L2T_STARS_indices_directory: str = None,
        L2T_STARS_model_directory: str = None,
        executable_filename: str = None,
        runconfig_filename: str = None,
        log_filename: str = None,
        build: str = None,
        processing_node: str = None,
        production_datetime: datetime = None,
        job_ID: str = None,
        instance_ID: str = None,
        product_counter: int = None,
        template_filename: str = None) -> str:
    """
    Generates an ECOv003 Downloader run-config XML file.
    """
    L2G_LSTE_filename = abspath(expanduser(L2G_LSTE_filename))

    if not exists(L2G_LSTE_filename):
        raise IOError(f"L2G LSTE file not found: {L2G_LSTE_filename}")

    logger.info(f"L2G LSTE file: {cl.file(L2G_LSTE_filename)}")
    source_granule_ID = splitext(basename(L2G_LSTE_filename))[0]
    logger.info(f"source granule ID: {cl.name(source_granule_ID)}")

    if orbit is None:
        orbit = int(source_granule_ID.split("_")[-5])
    logger.info(f"orbit: {cl.val(orbit)}")

    if scene is None:
        scene = int(source_granule_ID.split("_")[-4])
    logger.info(f"scene: {cl.val(scene)}")

    if template_filename is None:
        template_filename = ECOv003_DL_TEMPLATE
    template_filename = abspath(expanduser(template_filename))

    run_ID = f"ECOv003_DL_{orbit:05d}_{scene:05d}"

    if working_directory is None:
        working_directory = run_ID
    working_directory = abspath(expanduser(working_directory))

    if runconfig_filename is None:
        runconfig_filename = join(working_directory, "runconfig", f"{run_ID}.xml")
    runconfig_filename = abspath(expanduser(runconfig_filename))

    if L2T_STARS_sources_directory is None:
        L2T_STARS_sources_directory = join(working_directory, STARS_SOURCES_DIRECTORY)
    L2T_STARS_sources_directory = abspath(expanduser(L2T_STARS_sources_directory))

    if L2T_STARS_indices_directory is None:
        L2T_STARS_indices_directory = join(working_directory, STARS_INDICES_DIRECTORY)
    L2T_STARS_indices_directory = abspath(expanduser(L2T_STARS_indices_directory))

    if L2T_STARS_model_directory is None:
        L2T_STARS_model_directory = join(working_directory, STARS_MODEL_DIRECTORY)
    L2T_STARS_model_directory = abspath(expanduser(L2T_STARS_model_directory))

    if executable_filename is None:
        executable_filename = which("ECOv003_DL")
    if executable_filename is None:
        executable_filename = "ECOv003_DL"

    if log_filename is None:
        log_filename = join(working_directory, f"{run_ID}.log")
    log_filename = abspath(expanduser(log_filename))

    if build is None:
        build = BUILD

    if processing_node is None:
        processing_node = socket.gethostname()

    if production_datetime is None:
        production_datetime = datetime.utcnow()
    if isinstance(production_datetime, datetime):
        production_datetime = str(production_datetime)

    if job_ID is None:
        job_ID = production_datetime

    if instance_ID is None:
        instance_ID = str(uuid4())

    if product_counter is None:
        product_counter = 1

    logger.info(f"generating run-config for orbit {cl.val(orbit)} scene {cl.val(scene)}")
    logger.info(f"loading ECOv003_DL template: {cl.file(template_filename)}")

    with open(template_filename, "r") as file:
        template = file.read()

    logger.info(f"orbit: {cl.val(orbit)}")
    template = template.replace("orbit_number", f"{orbit:05d}")
    logger.info(f"scene: {cl.val(scene)}")
    template = template.replace("scene_ID", f"{scene:03d}")

    L2G_LSTE_filename = abspath(expanduser(L2G_LSTE_filename))
    logger.info(f"L2G_LSTE file: {cl.file(L2G_LSTE_filename)}")
    template = template.replace("L2G_LSTE_filename", L2G_LSTE_filename)

    if len(L2T_LSTE_filenames) == 0:
        raise ValueError(f"no L2T LSTE filenames given")

    logger.info(f"listing {len(L2T_LSTE_filenames)} L2T_LSTE files: ")

    L2T_LSTE_filenames_XML = "\n            ".join([
        f"<element>{abspath(expanduser(filename))}</element>"
        for filename
        in L2T_LSTE_filenames
    ])
    template = template.replace("<element>L2T_LSTE_filename1</element>", L2T_LSTE_filenames_XML)

    logger.info(f"working directory: {cl.dir(working_directory)}")
    template = template.replace("working_directory", working_directory)
    logger.info(f"L2T STARS sources directory: {cl.dir(L2T_STARS_sources_directory)}")
    template = template.replace("L2T_STARS_sources_directory", L2T_STARS_sources_directory)
    logger.info(f"L2T STARS indices directory: {cl.dir(L2T_STARS_indices_directory)}")
    template = template.replace("L2T_STARS_indices_directory", L2T_STARS_indices_directory)
    logger.info(f"L2T STARS model directory: {cl.dir(L2T_STARS_model_directory)}")
    template = template.replace("L2T_STARS_model_directory", L2T_STARS_model_directory)
    logger.info(f"executable: {cl.file(executable_filename)}")
    template = template.replace("executable_filename", executable_filename)
    logger.info(f"run-config: {cl.file(runconfig_filename)}")
    template = template.replace("runconfig_filename", runconfig_filename)
    logger.info(f"log: {cl.file(log_filename)}")
    template = template.replace("log_filename", log_filename)
    logger.info(f"build: {cl.val(build)}")
    template = template.replace("build_ID", build)
    logger.info(f"processing node: {cl.val(processing_node)}")
    template = template.replace("processing_node", processing_node)
    logger.info(f"production date/time: {cl.time(production_datetime)}")
    template = template.replace("production_datetime", production_datetime)
    logger.info(f"job ID: {cl.val(job_ID)}")
    template = template.replace("job_ID", job_ID)
    logger.info(f"instance ID: {cl.val(instance_ID)}")
    template = template.replace("instance_ID", instance_ID)
    logger.info(f"product counter: {cl.val(product_counter)}")
    template = template.replace("product_counter", f"{product_counter:02d}")

    makedirs(dirname(abspath(runconfig_filename)), exist_ok=True)
    logger.info(f"writing run-config file: {cl.file(runconfig_filename)}")

    with open(runconfig_filename, "w") as file:
        file.write(template)

    return runconfig_filename


class ECOv003DLConfig(ECOSTRESSRunConfig):
    """
    Parses and holds the configuration for the ECOv003 Downloader PGE from a run-config XML file.
    Inherits from ECOSTRESSRunConfig for common run-config parsing functionalities.
    """
    def __init__(self, filename: str):
        try:
            logger.info(f"loading ECOv003_DL run-config: {cl.file(filename)}")
            runconfig = read_runconfig(filename)

            if "StaticAncillaryFileGroup" not in runconfig:
                raise MissingRunConfigValue(f"missing StaticAncillaryFileGroup in ECOv003_DL run-config: {filename}")
            if "ECOv003_DL_WORKING" not in runconfig["StaticAncillaryFileGroup"]:
                raise MissingRunConfigValue(
                    f"missing StaticAncillaryFileGroup/ECOv003_DL_WORKING in ECOv003_DL run-config: {filename}")
            working_directory = abspath(runconfig["StaticAncillaryFileGroup"]["ECOv003_DL_WORKING"])
            logger.info(f"working directory: {cl.dir(working_directory)}")

            if "L2T_STARS_SOURCES" not in runconfig["StaticAncillaryFileGroup"]:
                raise MissingRunConfigValue(
                    f"missing StaticAncillaryFileGroup/L2T_STARS_SOURCES in ECOv003_DL run-config: {filename}")
            L2T_STARS_sources_directory = abspath(runconfig["StaticAncillaryFileGroup"]["L2T_STARS_SOURCES"])
            logger.info(f"L2T STARS sources directory: {cl.dir(L2T_STARS_sources_directory)}")

            if "L2T_STARS_INDICES" not in runconfig["StaticAncillaryFileGroup"]:
                raise MissingRunConfigValue(
                    f"missing StaticAncillaryFileGroup/L2T_STARS_INDICES in ECOv003_DL run-config: {filename}")
            L2T_STARS_indices_directory = abspath(runconfig["StaticAncillaryFileGroup"]["L2T_STARS_INDICES"])
            logger.info(f"L2T STARS indices directory: {cl.dir(L2T_STARS_indices_directory)}")

            if "L2T_STARS_MODEL" not in runconfig["StaticAncillaryFileGroup"]:
                raise MissingRunConfigValue(
                    f"missing StaticAncillaryFileGroup/L2T_STARS_MODEL in ECOv003_DL run-config: {filename}")
            L2T_STARS_model_directory = abspath(runconfig["StaticAncillaryFileGroup"]["L2T_STARS_MODEL"])
            logger.info(f"L2T STARS model directory: {cl.dir(L2T_STARS_model_directory)}")

            if "ProductPathGroup" not in runconfig:
                raise MissingRunConfigValue(f"missing ProductPathGroup in ECOv003_DL run-config: {filename}")

            if "InputFileGroup" not in runconfig:
                raise MissingRunConfigValue(f"missing InputFileGroup in ECOv003_DL run-config: {filename}")
            if "L2G_LSTE" not in runconfig["InputFileGroup"]:
                raise MissingRunConfigValue(f"missing InputFileGroup/L2G_LSTE in ECOv003_DL run-config: {filename}")
            L2G_LSTE_filename = abspath(runconfig["InputFileGroup"]["L2G_LSTE"])
            logger.info(f"L2G_LSTE file: {cl.file(L2G_LSTE_filename)}")

            if "L2T_LSTE" not in runconfig["InputFileGroup"]:
                raise MissingRunConfigValue(
                    f"missing InputFileGroup/L2T_LSTE in ECOv003_DL run-config: {filename}")
            L2T_LSTE_filenames = runconfig["InputFileGroup"]["L2T_LSTE"]
            logger.info(f"reading {len(L2T_LSTE_filenames)} L2T_LSTE files")

            orbit = int(runconfig["Geometry"]["OrbitNumber"])
            logger.info(f"orbit: {cl.val(orbit)}")
            if "SceneId" not in runconfig["Geometry"]:
                raise MissingRunConfigValue(f"missing Geometry/SceneId in L2T_STARS run-config: {filename}")
            scene = int(runconfig["Geometry"]["SceneId"])
            logger.info(f"scene: {cl.val(scene)}")

            if "BuildID" not in runconfig["PrimaryExecutable"]:
                raise MissingRunConfigValue(
                    f"missing PrimaryExecutable/BuildID in L1_L2_RAD_LSTE run-config {filename}")
            build = str(runconfig["PrimaryExecutable"]["BuildID"])

            if "ProductCounter" not in runconfig["ProductPathGroup"]:
                raise MissingRunConfigValue(
                    f"missing ProductPathGroup/ProductCounter in L1_L2_RAD_LSTE run-config {filename}")
            product_counter = int(runconfig["ProductPathGroup"]["ProductCounter"])

            time_UTC = parser.parse(basename(L2G_LSTE_filename).split("_")[-3])

            PGE_name = "DOWNLOADER"
            PGE_version = __version__

            self.working_directory = working_directory
            self.L2G_LSTE_filename = L2G_LSTE_filename
            self.L2T_LSTE_filenames = L2T_LSTE_filenames
            self.L2T_STARS_sources_directory = L2T_STARS_sources_directory
            self.L2T_STARS_indices_directory = L2T_STARS_indices_directory
            self.L2T_STARS_model_directory = L2T_STARS_model_directory
            self.orbit = orbit
            self.scene = scene
            self.product_counter = product_counter
            self.time_UTC = time_UTC
            self.PGE_name = PGE_name
            self.PGE_version = PGE_version
        except MissingRunConfigValue as e:
            raise e
        except ECOSTRESSExitCodeException as e:
            raise e
        except Exception as e:
            logger.exception(e)
            raise UnableToParseRunConfig(f"unable to parse run-config file: {filename}")


def ECOv003_DL(runconfig_filename: str, tiles: List[str] = None) -> int:
    """
    ECOSTRESS Collection 3 Downloader PGE.
    Orchestrates source data downloads across all land tiles in a scene while
    reusing SentinelTileGrid, HLS2Connection, and VCD43NRT instances across tiles.
    """
    exit_code = SUCCESS_EXIT_CODE

    cl.configure()
    logger = logging.getLogger(__name__)

    try:
        logger.info(f"ECOSTRESS Collection 3 Downloader PGE ({cl.val(__version__)})")
        logger.info(f"run-config: {cl.file(runconfig_filename)}")
        runconfig = ECOv003DLConfig(runconfig_filename)

        working_directory = runconfig.working_directory
        logger.info(f"working directory: {cl.dir(working_directory)}")
        L2T_STARS_sources_directory = runconfig.L2T_STARS_sources_directory
        logger.info(f"L2T STARS sources directory: {cl.dir(L2T_STARS_sources_directory)}")
        L2T_STARS_indices_directory = runconfig.L2T_STARS_indices_directory
        logger.info(f"L2T STARS indices directory: {cl.dir(L2T_STARS_indices_directory)}")
        L2T_STARS_model_directory = runconfig.L2T_STARS_model_directory
        logger.info(f"L2T STARS model directory: {cl.dir(L2T_STARS_model_directory)}")
        L2G_LSTE_filename = runconfig.L2G_LSTE_filename
        logger.info(f"L2G LSTE file: {cl.file(L2G_LSTE_filename)}")

        orbit = runconfig.orbit
        logger.info(f"orbit: {cl.val(orbit)}")
        scene = runconfig.scene
        logger.info(f"scene: {cl.val(scene)}")

        time_UTC = runconfig.time_UTC

        L2T_LSTE_filenames = runconfig.L2T_LSTE_filenames
        logger.info(
            f"processing {cl.val(len(L2T_LSTE_filenames))} tiles for orbit {cl.val(orbit)} scene {cl.val(scene)}")

        # Instantiate SentinelTileGrid once per scene rather than inside the per-tile loop
        sentinel_tiles = SentinelTileGrid(target_resolution=TARGET_RESOLUTION)
        HLS_connection = None
        VCD43NRT_connection = None

        for L2T_LSTE_filename in L2T_LSTE_filenames:
            L2T_LSTE_granule = L2TLSTE(L2T_LSTE_filename)
            tile = L2T_LSTE_granule.tile

            if not sentinel_tiles.land(tile):
                logger.warning(f"Sentinel tile {tile} is not on land. Skipping processing for this tile.")
                continue

            if tiles is not None and tile not in tiles:
                logger.info(f"Skipping tile {tile} as it's not in the specified --tiles list.")
                continue

            logger.info(f"L2T LSTE filename: {cl.file(L2T_LSTE_filename)}")
            logger.info(f"orbit: {cl.val(orbit)} scene: {cl.val(scene)} tile: {cl.val(tile)}")

            # Lazily initialize shared connections once on the first valid land tile
            if HLS_connection is None:
                HLS_download_directory = join(L2T_STARS_sources_directory, HLS_DOWNLOAD_DIRECTORY)
                logger.info(f"Connecting to CMR Search server: {CMR_SEARCH_URL}")
                try:
                    HLS_connection = HLS2Connection(
                        working_directory=working_directory,
                        download_directory=HLS_download_directory,
                        target_resolution=TARGET_RESOLUTION,
                    )
                except CMRServerUnreachable as e:
                    logger.exception(e)
                    raise AuxiliaryServerUnreachable(
                        f"Unable to connect to CMR Search server: {CMR_SEARCH_URL}"
                    )

            if VCD43NRT_connection is None:
                VCD43NRT_download_directory = join(L2T_STARS_sources_directory, VCD43NRT_DOWNLOAD_DIRECTORY)
                VCD43NRT_mosaic_directory = join(L2T_STARS_sources_directory, VCD43NRT_MOSAIC_DIRECTORY)
                GEOS5FP_download_directory = join(L2T_STARS_sources_directory, GEOS5FP_DOWNLOAD_DIRECTORY)
                VCD43NRT_input_products_directory = join(
                    L2T_STARS_sources_directory, VCD43NRT_INPUT_PRODUCTS_DIRECTORY
                )
                VCD43NRT_products_directory = join(L2T_STARS_sources_directory, VCD43NRT_PRODUCTS_DIRECTORY)
                VCD43NRT_staging_directory = join(L2T_STARS_sources_directory, VCD43NRT_STAGING_DIRECTORY)
                try:
                    VCD43NRT_connection = VCD43NRT(
                        working_directory=working_directory,
                        download_directory=VCD43NRT_download_directory,
                        mosaic_directory=VCD43NRT_mosaic_directory,
                        GEOS5FP_download=GEOS5FP_download_directory,
                        VNP09GA_directory=VCD43NRT_input_products_directory,
                        VCD43NRT_directory=VCD43NRT_products_directory,
                        VCD43NRT_staging_directory=VCD43NRT_staging_directory,
                        mission=VCD43NRT_MISSION_PRIORITY[0],
                        mission_priority=VCD43NRT_MISSION_PRIORITY,
                        fallback_mode=True,
                    )
                except VCD43NRTCMRServerUnreachable as e:
                    logger.exception(e)
                    raise AuxiliaryServerUnreachable(
                        "Unable to connect to the VIIRS CMR search service."
                    )

            L2T_STARS_runconfig_filename = generate_L2T_STARS_runconfig(
                L2T_LSTE_filename=L2T_LSTE_filename,
                orbit=orbit,
                scene=scene,
                tile=tile,
                time_UTC=time_UTC,
                working_directory=working_directory,
                sources_directory=L2T_STARS_sources_directory,
                indices_directory=L2T_STARS_indices_directory,
                model_directory=L2T_STARS_model_directory
            )

            exit_code = L2T_STARS(
                runconfig_filename=L2T_STARS_runconfig_filename,
                sources_only=True,
                HLS_connection=HLS_connection,
                VCD43NRT_connection=VCD43NRT_connection,
            )

            if exit_code == LAND_FILTER:
                logger.warning(f"L2T_STARS reported that Sentinel tile {tile} is not on land. Skipping.")
                continue

            if exit_code != 0:
                logger.error(f"L2T_STARS failed for tile {tile} with exit code {exit_code}. Aborting.")
                return exit_code

    except ECOSTRESSExitCodeException as exception:
        logger.exception(f"An ECOSTRESS specific error occurred: {exception}")
        exit_code = exception.exit_code

    return exit_code


def main(argv=sys.argv):
    """
    Main entry point for the ECOv003_DL PGE.
    """
    cl.configure()
    logger = logging.getLogger(__name__)

    parser = argparse.ArgumentParser(
        description=f"ECOSTRESS Collection 3 Downloader PGE ({__version__}).",
        formatter_class=argparse.RawTextHelpFormatter
    )
    parser.add_argument(
        "runconfig_filename",
        type=str,
        help="Path to the XML run-config file for ECOv003_DL."
    )
    parser.add_argument(
        "--tiles",
        nargs='*',
        default=None,
        help="Optional: Space-separated list of specific Sentinel tile IDs (e.g., '30SWJ 30SXJ') "
             "to process. If not provided, all tiles in the run-config will be processed."
    )
    parser.add_argument(
        "--version",
        action="version",
        version=f"%(prog)s {__version__}",
        help="Show program's version number and exit."
    )

    args = parser.parse_args(argv[1:])

    if not exists(args.runconfig_filename):
        logger.error(f"Run-config file not found: {cl.file(args.runconfig_filename)}")
        return RUNCONFIG_FILENAME_NOT_SUPPLIED

    logger.info(f"Starting ECOSTRESS Collection 3 Downloader PGE ({cl.val(__version__)})")
    exit_code = ECOv003_DL(runconfig_filename=args.runconfig_filename, tiles=args.tiles)
    logger.info(f"ECOSTRESS Collection 3 Downloader PGE finished with exit code: {cl.val(exit_code)}")

    return exit_code


if __name__ == "__main__":
    sys.exit(main(argv=sys.argv))
