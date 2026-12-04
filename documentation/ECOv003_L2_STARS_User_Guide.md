# ECOSTRESS Collection 3 Level-2 STARS NDVI & Albedo Data Product User Guide

**ECOsystem Spaceborne Thermal Radiometer Experiment on Space Station (ECOSTRESS)**

**December 4, 2026**

## Authors

**Gregory H. Halverson**  
ECOSTRESS Science Team  
Jet Propulsion Laboratory  
California Institute of Technology

**Margaret Johnson**  
ECOSTRESS Science Team  
Jet Propulsion Laboratory  
California Institute of Technology

**Simon Hook**  
ECOSTRESS Science Team  
Jet Propulsion Laboratory  
California Institute of Technology

**Kerry Cawse-Nicholson**  
ECOSTRESS Science Team  
Jet Propulsion Laboratory  
California Institute of Technology

**Claire Villanueva-Weeks**  
ECOSTRESS Science Team  
Jet Propulsion Laboratory  
California Institute of Technology

---

*© 2026 California Institute of Technology. Government sponsorship acknowledged.*

**National Aeronautics and Space Administration**  
Jet Propulsion Laboratory  
4800 Oak Grove Drive  
Pasadena, California 91109-8099  
California Institute of Technology

This research was carried out at the Jet Propulsion Laboratory,
California Institute of Technology, under a contract with the National
Aeronautics and Space Administration.

Reference herein to any specific commercial product, process, or service
by trade name, trademark, manufacturer, or otherwise, does not
constitute or imply its endorsement by the United States Government or
the Jet Propulsion Laboratory, California Institute of Technology.

© 2026. California Institute of Technology. Government sponsorship
acknowledged.

---

This User Guide provides practical information for accessing, understanding, and using the ECOSTRESS Collection 3 Level-2 STARS NDVI & Albedo data products. It covers product specifications, data access procedures, file formats, quality assessment, and recommended processing workflows.

For detailed information on the scientific methodology, mathematical formulations, and algorithm implementation, please refer to the companion **ECOSTRESS Collection 3 Level-2 STARS NDVI & Albedo Algorithm Theoretical Basis Document (ATBD)**.

This guide is designed to be a living document that is updated as the products evolve and user feedback is incorporated.

**Contacts**

Readers seeking additional information about this product may contact
the following:

- Gregory Halverson\
  Jet Propulsion Laboratory\
  4800 Oak Grove Dr.\
  Pasadena, CA 91109\
  Email: <gregory.h.halverson@jpl.nasa.gov>\
  Office: (626) 660-6818

- Kerry Cawse-Nicholson\
  MS 183-601\
  Jet Propulsion Laboratory\
  4800 Oak Grove Dr.\
  Pasadena, CA 91109\
  Email: <kerry-anne.cawse-nicholson@jpl.nasa.gov>\
  Office: (818) 354-1594

- Margaret Johnson\
  Jet Propulsion Laboratory\
  4800 Oak Grove Dr.\
  Pasadena, CA 91109\
  Email: <maggie.johnson@jpl.nasa.gov>\
  Office: (818) 354-8885

- Simon Hook\
  MS 183-600\
  Jet Propulsion Laboratory\
  4800 Oak Grove Dr.\
  Pasadena, CA 91109\
  Email: <simon.j.hook@jpl.nasa.gov>\
  Office: (818) 354-0974

---

## Table of Contents

1. [Introduction](#introduction)
   - [Product Overview](#product-overview)
   - [File Format and Structure](#file-format-and-structure)
   - [Spatial and Temporal Characteristics](#spatial-and-temporal-characteristics)
   - [Data Access and Availability](#data-access-and-availability)
2. [Product Specifications](#product-specifications)
   - [Data Layers](#data-layers)
   - [Quality Flags](#quality-flags)
3. [Data Usage Guidelines](#data-usage-guidelines)
   - [Recommended Processing Workflow](#recommended-processing-workflow)
   - [Software Compatibility](#software-compatibility)
   - [Quality Assessment](#quality-assessment)
4. [Common Applications](#common-applications)
5. [Troubleshooting](#troubleshooting)
6. [Metadata](#metadata)
7. [Acknowledgements](#acknowledgements)
8. [References](#references)

### List of Tables

- Table 1: Listing of ECOSTRESS tiled products long names and short names
- Table 2: Listing of the L2T STARS data layers
- Table 3: StandardMetadata fields in L2T/L3T/L4T products
- Table 4: ProductMetadata fields in L2T/L3T/L4T products

---

# Introduction

## Product Overview

The ECOSTRESS Collection 3 Level-2 STARS NDVI & Albedo product (`L2T_STARS`) provides high-resolution (70 m) estimates of Normalized Difference Vegetation Index (NDVI) and broadband shortwave albedo that are temporally and spatially coincident with each daytime ECOSTRESS Land Surface Temperature & Emissivity (`L2T_LSTE`) observation.

These products are generated using the **Spatial Timeseries for Automated high-Resolution multi-Sensor data fusion (STARS)** algorithm, which optimally combines:

- **High spatial resolution** data from Harmonized Landsat Sentinel (HLS) 2.0 products (30 m native, resampled to 70 m, 3–5 day revisit)
- **High temporal resolution** daily VIIRS surface-reflectance data (SNPP VNP09GA, JPSS-1 VJ109GA, or JPSS-2 VJ209GA; 500 m native for NDVI and 1 km native for albedo, gridded to 490 m and 980 m MGRS-aligned grids prior to fusion)

The result is gap-filled, analysis-ready NDVI and albedo data at ECOSTRESS resolution with quantified uncertainties, dynamic coarse-sensor bias estimates, and 7-day HLS availability indicators, essential for evapotranspiration modeling and land surface analysis.

| Product Long Name | Product Short Name |
|----------------------------------------|--------------------|
| STARS NDVI/Albedo | L2T STARS |
| Ecosystem Auxiliary Inputs | L3T ETAUX |
| Evapotranspiration Ensemble | L3T JET |
| DisALEXI-JPL Evapotranspiration | L3T ET ALEXI |
| Evaporative Stress Index | L4T ESI |
| DisALEXI-JPL Evaporative Stress Index | L4T ESI ALEXI |
| Water Use Efficiency | L4T WUE |

**Table 1.** Listing of ECOSTRESS tiled products long names and short names.

## File Format and Structure

### Cloud-Optimized GeoTIFF (COG) Format

All `L2T_STARS` products are distributed as zipped archives of ZSTD-compressed Cloud-Optimized GeoTIFFs (COGs), providing:

- **Efficient streaming** and partial HTTP range-request data access
- **Universal compatibility** with GIS software and geospatial programming libraries
- **Built-in internal overviews (pyramids)** for multi-resolution visualization
- **Standardized georeferencing** with embedded MGRS UTM spatial reference information

### Tiling System

- **Tiling scheme**: Sentinel-2 Military Grid Reference System (MGRS) UTM tile grid (matching `L2T_LSTE`)
- **Tile extent**: $109.76\text{ km} \times 109.76\text{ km}$
- **Target fine grid**: $70\text{ m} \times 70\text{ m}$ ($1,568 \times 1,568$ pixels per tile)
- **Coarse NDVI bias grid**: $490\text{ m} \times 490\text{ m}$ ($224 \times 224$ cells per tile; $7 \times 7$ block of 70 m pixels per cell)
- **Coarse albedo bias grid**: $980\text{ m} \times 980\text{ m}$ ($112 \times 112$ cells per tile; $14 \times 14$ block of 70 m pixels per cell)
- **Projection**: UTM zone-specific (WGS 84)

### File Naming Convention

Granule archive:

```text
ECOv003_L2T_STARS_{TILE}_{YYYYMMDD}_{CC}.zip
```

Example granule archive:

```text
ECOv003_L2T_STARS_11SPS_20241008_01.zip
```

Individual data layer files inside the archive:

```text
ECOv003_L2T_STARS_{TILE}_{YYYYMMDD}_{CC}_{LAYER}.tif
```

Example data layer:

```text
ECOv003_L2T_STARS_11SPS_20241008_01_NDVI.tif
```

where:

- `{TILE}` is the 5-character Sentinel-2 MGRS tile identifier (e.g., `11SPS`, without a leading `T`)
- `{YYYYMMDD}` is the UTC acquisition date matching the coincident `L2T_LSTE` overpass date
- `{CC}` is the two-digit collection/build cycle counter (e.g., `01`)
- `{LAYER}` is one of the 10 data layer names listed in Table 2

### File Components

Each `L2T_STARS` granule archive contains:

- **Data files**: 10 ZSTD-compressed Cloud-Optimized GeoTIFF (`.tif`) files—one for each NDVI, albedo, uncertainty, bias, and flag layer
- **Browse image**: PNG preview image (`ECOv003_L2T_STARS_{TILE}_{YYYYMMDD}_{CC}.png`) for quick visual inspection
- **Metadata files**: JSON (`ECOv003_L2T_STARS_{TILE}_{YYYYMMDD}_{CC}.json`) and XML (`ECOv003_L2T_STARS_{TILE}_{YYYYMMDD}_{CC}.xml`) files containing `StandardMetadata` and `ProductMetadata`

## Spatial and Temporal Characteristics

### Spatial Resolution

- **Primary & uncertainty grids**: $70\text{ m} \times 70\text{ m}$ ($1,568 \times 1,568$ pixels)
- **Coarse bias grids**: $490\text{ m} \times 490\text{ m}$ ($224 \times 224$ cells) for NDVI bias layers; $980\text{ m} \times 980\text{ m}$ ($112 \times 112$ cells) for albedo bias layers
- **Coordinate system**: Sentinel-2 MGRS UTM (zone-specific)
- **Spatial extent**: All land MGRS tiles intersected by daytime ECOSTRESS overpasses

### Temporal Resolution

- **Observation frequency**: Generated per daytime ECOSTRESS `L2T_LSTE` tile overpass (variable ISS revisit, typically 3–5 days)
- **Temporal coverage**: Daytime overpasses only
- **Data continuity**: Spatially and temporally gap-filled using a 7-day trailing Kalman filter assimilation window (with a 16-day trailing window for VIIRS BRDF compositing)
- **Archive period**: 2018–present (Collection 3)

## Data Access and Availability

### Distribution and Access

The `L2T_STARS` products are distributed through:

- **NASA Earthdata Search**: <https://search.earthdata.nasa.gov/>
- **LP DAAC Data Pool**: <https://e4ftl01.cr.usgs.gov/>
- **NASA Worldview**: <https://worldview.earthdata.nasa.gov/>
- **AppEEARS**: <https://appeears.earthdatacloud.nasa.gov/>

### Data Latency

- **Near Real-Time**: Products are typically available within 1–3 days of ECOSTRESS observation, depending on upstream HLS and VIIRS input availability
- **Reprocessing**: Historical data are reprocessed as algorithm improvements are implemented

### Spatial Coverage

- **Global land areas** intersected by ECOSTRESS overpasses (within ISS orbital inclination limits, approximately $\pm 52^{\circ}$ latitude)
- **Tiled format** using the Sentinel-2 MGRS tiling system

### Authentication Requirements

- NASA Earthdata Login account required for data access
- Free registration at: <https://urs.earthdata.nasa.gov/>

---

# Product Specifications

## Data Layers

The `L2T_STARS` product contains 10 data layers providing gap-filled NDVI and broadband shortwave albedo estimates alongside posterior uncertainties, dynamic coarse-sensor bias states, and 7-day HLS availability flags:

### Primary Data Products

- **`NDVI`**: Normalized Difference Vegetation Index estimates at 70 m
- **`albedo`**: Broadband shortwave blue-sky albedo estimates at 70 m

### Uncertainty Products

- **`NDVI-UQ`**: One-sigma posterior uncertainty (standard deviation) of NDVI estimates at 70 m
- **`albedo-UQ`**: One-sigma posterior uncertainty (standard deviation) of albedo estimates at 70 m

### Bias Correction Products

- **`NDVI-bias`**: Dynamic coarse-sensor bias state between VIIRS and HLS NDVI on the 490 m MGRS-aligned grid
- **`NDVI-bias-UQ`**: One-sigma posterior uncertainty of the coarse NDVI bias state at 490 m
- **`albedo-bias`**: Dynamic coarse-sensor bias state between VIIRS and HLS albedo on the 980 m MGRS-aligned grid
- **`albedo-bias-UQ`**: One-sigma posterior uncertainty of the coarse albedo bias state at 980 m

### Data Availability Flag Products

- **`NDVI-flag`**: Integer indicator of whether high-resolution HLS NDVI observations were assimilated within the trailing 7-day window (`0` = HLS available; `1` = no HLS available)
- **`albedo-flag`**: Integer indicator of whether high-resolution HLS albedo observations were assimilated within the trailing 7-day window (`0` = HLS available; `1` = no HLS available)

| Layer Name | Description | Grid / Dimensions | Type | Units | Valid Range | Fill |
|------------------|----------------------------------------|-------------------------|---------|---------------|-------------|-------|
| `NDVI` | Normalized Difference Vegetation Index | 70 m ($1,568 \times 1,568$) | float32 | Dimensionless | -1.0 to 1.0 | NaN |
| `NDVI-UQ` | NDVI One-sigma Uncertainty | 70 m ($1,568 \times 1,568$) | float32 | Dimensionless | $\ge 0.0$ | NaN |
| `NDVI-bias` | Coarse VIIRS–HLS NDVI Bias | 490 m ($224 \times 224$) | float32 | Dimensionless | Unbounded | NaN |
| `NDVI-bias-UQ` | Coarse NDVI Bias Uncertainty | 490 m ($224 \times 224$) | float32 | Dimensionless | $\ge 0.0$ | NaN |
| `NDVI-flag` | 7-day HLS Availability Flag (NDVI) | 70 m ($1,568 \times 1,568$) | int32 | Unitless | 0 or 1 | -9999 |
| `albedo` | Broadband Shortwave Albedo | 70 m ($1,568 \times 1,568$) | float32 | Dimensionless | 0.0 to 1.0 | NaN |
| `albedo-UQ` | Albedo One-sigma Uncertainty | 70 m ($1,568 \times 1,568$) | float32 | Dimensionless | $\ge 0.0$ | NaN |
| `albedo-bias` | Coarse VIIRS–HLS Albedo Bias | 980 m ($112 \times 112$) | float32 | Dimensionless | Unbounded | NaN |
| `albedo-bias-UQ` | Coarse Albedo Bias Uncertainty | 980 m ($112 \times 112$) | float32 | Dimensionless | $\ge 0.0$ | NaN |
| `albedo-flag` | 7-day HLS Availability Flag (Albedo) | 70 m ($1,568 \times 1,568$) | int32 | Unitless | 0 or 1 | -9999 |

**Table 2.** `L2T_STARS` data layer specifications.

## Quality Flags

### High-Resolution Observation Availability Flags

Two `int32` flag layers (`NDVI-flag` and `albedo-flag`) are provided on the 70 m target grid to indicate whether direct high-resolution HLS observations contributed to the posterior estimate within the trailing 7-day assimilation window:

- **`0`**: At least one valid, cloud-free HLS observation was assimilated within the trailing 7 days of the target ECOSTRESS date
- **`1`**: No valid HLS observations were available within the trailing 7 days (estimate relies on prior state propagation and coarse VIIRS updates)
- **`-9999`**: No-data fill value (e.g., outside valid land/tile mask)

### Upstream Cloud and Water Screening

Unlike `L2T_LSTE`, `L2T_STARS` granules do **not** contain separate `cloud` or `water` mask layers—because STARS produces gap-filled surface estimates for every daytime `L2T_LSTE` overpass even when the ECOSTRESS overpass itself is partially cloudy. Cloud and snow/ice screening is performed upstream on the HLS (`Fmask`) and VIIRS surface-reflectance inputs prior to Kalman filtering. Users who wish to mask clouds or open water at the exact ECOSTRESS overpass time should apply the `cloud` and `water` layers from the coincident `L2T_LSTE` granule.

---

# Data Usage Guidelines

## Recommended Processing Workflow

When working with `L2T_STARS` granules in Python, extract the `.zip` archive (or read directly via GDAL's `/vsizip/` virtual filesystem) and inspect both the primary layers and their corresponding `*-UQ` and `*-flag` layers:

```python
import rioxarray as rxr
from rasterio.enums import Resampling

granule = "ECOv003_L2T_STARS_11SPS_20241008_01.zip"
prefix = "ECOv003_L2T_STARS_11SPS_20241008_01"

ndvi = rxr.open_rasterio(f"zip://{granule}!{prefix}_NDVI.tif").squeeze()
ndvi_uq = rxr.open_rasterio(f"zip://{granule}!{prefix}_NDVI-UQ.tif").squeeze()
ndvi_flag = rxr.open_rasterio(f"zip://{granule}!{prefix}_NDVI-flag.tif").squeeze()

albedo = rxr.open_rasterio(f"zip://{granule}!{prefix}_albedo.tif").squeeze()
albedo_uq = rxr.open_rasterio(f"zip://{granule}!{prefix}_albedo-UQ.tif").squeeze()
albedo_flag = rxr.open_rasterio(f"zip://{granule}!{prefix}_albedo-flag.tif").squeeze()

# Example: retain pixels with recent HLS observations (flag == 0) and low uncertainty
high_conf_ndvi = ndvi.where((ndvi_flag == 0) & (ndvi_uq < 0.05))
```

Note that `NDVI-bias` / `NDVI-bias-UQ` ($224 \times 224$ at 490 m) and `albedo-bias` / `albedo-bias-UQ` ($112 \times 112$ at 980 m) are aligned to integer blocks ($7 \times 7$ and $14 \times 14$, respectively) of the 70 m MGRS grid ($1,568 \times 1,568$). If you need to compare them pixel-by-pixel with 70 m layers, reproject them using nearest-neighbor resampling (`reproject_match(..., resampling=Resampling.nearest)`) so coarse cell boundaries are preserved without smoothing.

## Software Compatibility

### Python Libraries

- **rioxarray**: Recommended for xarray-based geospatial raster analysis and `/vsizip/` COG reading
- **GDAL / rasterio**: Low-level raster operations and COG overview access
- **xarray**: Multi-dimensional data analysis
- **matplotlib / cartopy**: Visualization and mapping

### R Packages

- **terra**: Modern raster data handling
- **raster**: Traditional raster operations
- **stars**: Spatiotemporal data cubes
- **sf**: Spatial data manipulation

### Desktop GIS Software

- **QGIS**: Free, open-source GIS (supports direct `.zip` and COG loading)
- **ArcGIS Pro**: Commercial GIS software
- **ENVI**: Specialized remote sensing software

### Command Line Tools

- **GDAL utilities**: `gdalinfo`, `gdal_translate`, `gdalwarp`

## Quality Assessment

### Uncertainty Interpretation

The uncertainty values (`NDVI-UQ` and `albedo-UQ`) represent one-sigma (standard deviation) posterior estimates from the STARS Kalman filtering algorithm. These values quantify the expected error in NDVI and albedo estimates due to:

- **Measurement noise** from input HLS and VIIRS sensors
- **Temporal interpolation** when direct high-resolution observations are unavailable
- **Inter-sensor bias drift** tracked by the dynamic coarse bias state
- **Spatial downscaling** from coarse (490 m / 980 m) to fine (70 m) resolution

**Relative uncertainty assessment:**

- **Lower uncertainty values** indicate more reliable estimates supported by recent, cloud-free HLS observations (`flag == 0`)
- **Higher uncertainty values** indicate greater reliance on temporal gap-filling (`flag == 1`) or persistent cloud cover
- **Context-dependent interpretation**: Acceptable uncertainty thresholds vary by application and study requirements

### Recommended Quality Filters

1. **Inspect `NDVI-flag` and `albedo-flag`**: Separate pixels constrained by recent HLS observations (`0`) from purely gap-filled pixels (`1`)
2. **Filter by uncertainty (`NDVI-UQ`, `albedo-UQ`)**: Apply application-specific uncertainty thresholds or use inverse-variance weighting
3. **Apply coincident `L2T_LSTE` masks**: Use the `cloud` and `water` layers from the matching `L2T_LSTE` granule when masking overpass-time clouds or open water
4. **Validate against field data**: Compare against local flux-tower or field radiometer observations when available

### Common Quality Issues

- **Elevated uncertainty during persistent cloud cover** when no HLS observations occur for more than 7 days (`flag == 1`)
- **Potential spatial smoothing** in heterogeneous terrain during extended HLS data gaps
- **Rapid surface transitions** (e.g., snowmelt, harvest, or wildfire) between HLS overpasses that temporarily increase posterior uncertainty until the next clear HLS acquisition

---

# Common Applications

## Scientific Research

- **Evapotranspiration modeling**: Primary vegetation and surface energy balance inputs for `L3T_ETAUX` and `L3T_JET`
- **Vegetation monitoring**: High-resolution phenology and canopy health assessment
- **Land surface energy balance**: Broadband shortwave albedo for net radiation modeling
- **Climate and ecosystem studies**: Sub-field surface property characterization

## Agricultural Applications

- **Crop health monitoring**: 70 m NDVI time series analysis
- **Irrigation management**: Water stress and canopy cover tracking
- **Yield prediction**: Within-field vegetation vigor assessment
- **Precision agriculture**: Sub-field spatial variability mapping

## Environmental Monitoring

- **Drought assessment**: Vegetation stress indicators
- **Ecosystem health**: Biodiversity and habitat condition tracking
- **Land cover change**: Deforestation, disturbance, and urbanization monitoring
- **Fire risk and recovery**: Fuel greenness and post-fire burn recovery tracking

## Operational Uses

- **Water resource management**: ET-based agricultural and basin water budgets
- **Natural resource inventory**: Forest and rangeland assessment
- **Disaster response**: Rapid post-event vegetation and albedo assessment
- **Policy support**: Environmental compliance and restoration monitoring

---

# Troubleshooting

## Common Issues and Solutions

### Data Access Problems

**Issue**: Cannot download data from LP DAAC

**Solution**:

- Verify NASA Earthdata Login credentials (`~/.netrc` or bearer token)
- Check network connectivity and Earthdata service status
- Ensure proper authentication headers/redirects in download scripts

**Issue**: Archive appears corrupted or incomplete

**Solution**:

- Re-download the `.zip` granule archive
- Verify archive integrity with `unzip -t ECOv003_L2T_STARS_*.zip`
- Check published checksums in the granule metadata

### Data Processing Issues

**Issue**: Cannot open GeoTIFF files inside the `.zip` archive

**Solution**:

- Extract the `.zip` archive first or prefix the path with `zip://` (in `rioxarray`/`rasterio`) or `/vsizip/` (in GDAL)
- Update GDAL to version 3.1 or higher for full ZSTD-compressed COG support
- Verify file integrity with `gdalinfo`

**Issue**: Shape mismatch between bias layers and `NDVI`/`albedo` layers

**Solution**:

- `NDVI-bias` and `NDVI-bias-UQ` are stored on the native 490 m grid ($224 \times 224$), and `albedo-bias` and `albedo-bias-UQ` are stored on the native 980 m grid ($112 \times 112$), whereas `NDVI`, `albedo`, `*-UQ`, and `*-flag` are on the 70 m grid ($1,568 \times 1,568$). Resample bias layers with nearest-neighbor interpolation if you need a 70 m array.

**Issue**: Unexpected `NaN` or `-9999` values

**Solution**:

- Check that `-9999` is handled as the `int32` no-data value on `NDVI-flag` and `albedo-flag`
- Verify data values are within valid physical bounds (`-1.0` to `1.0` for NDVI; `0.0` to `1.0` for albedo)
- Check whether the tile lies outside valid land/HLS coverage

### Quality Assessment Problems

**Issue**: High uncertainty values across a tile

**Solution**:

- Check `NDVI-flag` and `albedo-flag`; if values are `1`, no cloud-free HLS observations were available within the trailing 7 days
- Consider seasonal atmospheric conditions (persistent cloud cover, heavy aerosols, or high solar zenith angles)

### Performance Issues

**Issue**: Slow data loading

**Solution**:

- Use COG-aware libraries (`rioxarray`, `rasterio`, GDAL 3.x) to read spatial windows or internal overviews rather than loading full global mosaics into memory

## Getting Help

### Support Resources

- **LP DAAC User Services**: <https://lpdaac.usgs.gov/contact-us/>
- **ECOSTRESS Documentation**: <https://ecostress.jpl.nasa.gov/>
- **Earthdata Forum**: <https://forum.earthdata.nasa.gov/>

### Reporting Issues

When reporting data quality issues, please provide:

- Product short name and collection/build version (e.g., `ECOv003_L2T_STARS`, build `01`)
- Specific MGRS tile ID and acquisition date
- Geographic coordinates of the issue
- Screenshots or data examples
- Description of expected vs. observed behavior

---

# Metadata

Each ECOSTRESS product bundle contains two sets of product metadata in JSON and XML formats:

- `ProductMetadata`
- `StandardMetadata`

Each product contains a custom set of `ProductMetadata` attributes, as listed in Table 4. The `StandardMetadata` attributes are consistent across products at each orbit/scene, as listed in Table 3.

| Name | Type |
|---------------------------------|---------|
| AncillaryInputPointer | string |
| AutomaticQualityFlag | string |
| AutomaticQualityFlagExplanation | string |
| BuildID | string |
| CRS | string |
| CampaignShortName | string |
| CollectionLabel | string |
| DataFormatType | string |
| DayNightFlag | string |
| EastBoundingCoordinate | float |
| FieldOfViewObstruction | string |
| ImageLines | float |
| ImageLineSpacing | integer |
| ImagePixels | float |
| ImagePixelSpacing | integer |
| InputPointer | string |
| InstrumentShortName | string |
| LocalGranuleID | string |
| LongName | string |
| NorthBoundingCoordinate | float |
| PGEName | string |
| PGEVersion | string |
| PlatformLongName | string |
| PlatformShortName | string |
| PlatformType | string |
| ProcessingEnvironment | string |
| ProcessingLevelDescription | string |
| ProcessingLevelID | string |
| ProducerAgency | string |
| ProducerInstitution | string |
| ProductionDateTime | string |
| ProductionLocation | string |
| RangeBeginningDate | string |
| RangeBeginningTime | string |
| RangeEndingDate | string |
| RangeEndingTime | string |
| RegionID | string |
| SISName | string |
| SISVersion | string |
| SceneBoundaryLatLonWKT | string |
| SceneID | string |
| ShortName | string |
| SouthBoundingCoordinate | float |
| StartOrbitNumber | string |
| StopOrbitNumber | string |
| WestBoundingCoordinate | float |

**Table 3.** Name and type of metadata fields contained in the common `StandardMetadata` group in each L2T/L3T/L4T product.

| Name | Type |
|--------------------------|---------|
| BandSpecification | float |
| NumberOfBands | integer |
| OrbitCorrectionPerformed | string |
| QAPercentCloudCover | float |
| QAPercentGoodQuality | float |
| AuxiliaryNWP | string |

**Table 4.** Name and type of metadata fields contained in the common `ProductMetadata` group in each L2T/L3T/L4T product.

---

# Acknowledgements

We would like to thank Joshua Fisher as the initial science lead of the ECOSTRESS mission and PI of the ROSES project to re-design the ECOSTRESS products.

We would like to thank the HLS and VIIRS teams for providing the input data products that make STARS data fusion possible, including the JPSS mission teams.

We would like to thank the entire ECOSTRESS Science Team for their contributions to algorithm development and product validation.

---

# References

## Primary Algorithm Reference

Johnson, M. C., G. Halverson, J. Susiluoto, K. Cawse-Nicholson, G. Hulley, and J. B. Fisher (2022), STARS: Spatial Timeseries for Automated high-Resolution multi-Sensor data fusion [Presentation], ECOSTRESS Science and Applications Team Meeting, Nov 2022, Ventura, CA. <https://ecostress.jpl.nasa.gov/downloads/science_team_meetings/2022/nov2022/>

## Related Documentation

- **ECOSTRESS L2T_STARS ATBD**: *ECOSTRESS Collection 3 Level-2 STARS NDVI & Albedo Algorithm Theoretical Basis Document* (ECOSTRESS Science Document no. D-1001465)
- **HLS User Guide**: <https://lpdaac.usgs.gov/documents/1698/HLS_User_Guide_V2.pdf>
- **VIIRS Surface Reflectance Guide**: <https://viirsland.gsfc.nasa.gov/PDF/VIIRS_Surf_Refl_UserGuide_v1.3.pdf>

## Supporting References

Kalman, R. E. (1960), A new approach to linear filtering and prediction problems, *Transactions of the ASME–Journal of Basic Engineering*, *82*(Series D), 35-45. <https://doi.org/10.1115/1.3662552>

Liang, S. (2001), Narrowband to broadband conversions of land surface albedo I: Algorithms, *Remote Sensing of Environment*, *76*(2), 213-238. <https://doi.org/10.1016/S0034-4257(00)00205-4>

Schaaf, C. (2017), MCD43A1 MODIS/Terra+Aqua BRDF/Albedo Model Parameters Daily L3 Global - 500m V006 [Data set], NASA EOSDIS Land Processes DAAC. <https://doi.org/10.5067/MODIS/MCD43A1.006>