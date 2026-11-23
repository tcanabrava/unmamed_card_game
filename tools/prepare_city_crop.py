#!/usr/bin/env python3
"""Prepare a local city crop from an OSM extract and a registered elevation raster."""
import argparse
import hashlib
import json
import math
from pathlib import Path

from fetch_real_maps import extract_geometry


def digest(path):
    with path.open("rb") as source:
        return hashlib.file_digest(source, "sha256").hexdigest()


def prepare(
    output, osm, dem, bbox, step_m=30., osm_source=None, elevation_source=None,
    elevation_credit=None, island_outline=None, outline_source=None,
):
    import numpy as np
    import rasterio
    from rasterio.transform import from_bounds
    from rasterio.vrt import WarpedVRT

    west, south, east, north = bbox
    if not (-180 <= west < east <= 180 and -85 <= south < north <= 85 and step_m > 0):
        raise ValueError("expected a west,south,east,north crop and positive elevation spacing")

    units_per_metre = 0.416
    metres_per_degree = 111320.
    k = metres_per_degree * math.cos(math.radians((north + south) * 0.5)) * units_per_metre
    y_scale = metres_per_degree * units_per_metre / k
    projection = {"K": k, "lat0": north, "lon0": west, "y_scale": y_scale, "shift": [0., 0.]}
    extent = ((east - west) * k, (north - south) * k * y_scale)
    step = step_m * units_per_metre
    width, height = (math.ceil(axis / step) + 1 for axis in extent)
    if width * height > 2_000_000:
        raise ValueError("crop is too large for this renderer; choose a district-sized extent")

    def project(lon, lat):
        return [round((lon - west) * k, 3), round((north - lat) * k * y_scale, 3)]

    island = None
    if island_outline:
        from shapely.geometry import Point, box, shape
        from shapely import transform as transform_geometry, unary_union
        from shapely.prepared import prep

        outline = json.loads(island_outline.read_text())
        if outline["type"] == "FeatureCollection":
            outline = unary_union([shape(feature["geometry"]) for feature in outline["features"]])
        else:
            outline = shape(outline["geometry"] if outline["type"] == "Feature" else outline)
        if outline.geom_type == "MultiPolygon":
            outline = max(outline.geoms, key=lambda polygon: polygon.area)
        if outline.geom_type != "Polygon" or not outline.is_valid or outline.is_empty:
            raise ValueError("island outline must contain a valid polygon")
        if not box(west, south, east, north).covers(outline):
            raise ValueError("crop must enclose the island outline")
        island = transform_geometry(
            outline, lambda x, y: ((x - west) * k, (north - y) * k * y_scale), interleaved=False,
        ).simplify(units_per_metre)
        contains_land = prep(island)

    def inside(point):
        if not all(0 <= value <= limit for value, limit in zip(point, extent)):
            return False
        return island is None or contains_land.covers(Point(point))

    # The raster grid is registered to the same projection as the OSM data.
    dx, dy = step / k, step / (k * y_scale)
    transform = from_bounds(
        west - dx / 2, north - (height - 0.5) * dy,
        west + (width - 0.5) * dx, north + dy / 2, width, height,
    )
    with rasterio.open(dem) as raster:
        with WarpedVRT(
            raster, crs="EPSG:4326", transform=transform, width=width, height=height,
            dtype="float32", nodata=-9999, resampling=rasterio.enums.Resampling.bilinear,
        ) as crop:
            elevations = crop.read(1, masked=True)
    if island is not None:
        from rasterio.features import geometry_mask
        from rasterio.transform import Affine

        land_samples = geometry_mask(
            [island], out_shape=(height, width),
            transform=Affine(step, 0., -step / 2., 0., step, -step / 2.),
            invert=True,
        )
        # The outlined land uses measured elevations. Surrounding water is at sea level.
        elevations = np.ma.where(land_samples, elevations, 0.)
    if np.ma.getmaskarray(elevations).any() or not np.isfinite(elevations).all():
        raise ValueError("elevation raster does not cover the full crop")

    roads, buildings, places, land = extract_geometry(osm, project, inside, units_per_metre)
    if island is not None:
        ocean = box(0., 0., (width - 1) * step, (height - 1) * step).difference(island)
        polygons = ocean.geoms if ocean.geom_type == "MultiPolygon" else [ocean]
        for polygon in polygons:
            rings = [polygon.exterior, *polygon.interiors]
            land.append({
                "kind": "sea",
                "rings": [[[round(x, 3), round(y, 3)] for x, y in ring.coords[:-1]] for ring in rings],
            })
    if not roads or not buildings:
        raise ValueError("OSM crop must contain roads and buildings")
    result = {
        "version": 1, "origin": [0., 0.], "step": step, "width": width, "height": height,
        "heights_m": elevations.round(2).astype("float64").round(2).ravel().tolist(),
        "vertical_scale": units_per_metre, "datum_m": math.floor(float(elevations.min()) / 10.) * 10.,
        "roads": roads, "buildings": buildings, "places": places, "land": land,
    }
    encoded = json.dumps(result, separators=(",", ":"), ensure_ascii=False).encode()
    manifest = {
        "schema": 1, "projection": projection, "bbox_wgs84": bbox,
        "prepared_sha256": hashlib.sha256(encoded).hexdigest(),
        "osm_source": osm_source or osm.name, "osm_license": "ODbL-1.0", "osm_sha256": digest(osm),
        "elevation_source": elevation_source or dem.name, "elevation_sha256": digest(dem),
        "elevation_credit": elevation_credit,
        "counts": {key: len(result[key]) for key in ("roads", "buildings", "places", "land")},
    }
    if island_outline:
        manifest["island_outline_source"] = outline_source or island_outline.name
        manifest["island_outline_sha256"] = digest(island_outline)
    output.mkdir(parents=True, exist_ok=True)
    (output / "terrain.json").write_bytes(encoded)
    (output / "sources.json").write_text(json.dumps(manifest, indent=2) + "\n")
    print(json.dumps(manifest["counts"]))


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--output", type=Path, required=True)
    parser.add_argument("--osm", type=Path, required=True)
    parser.add_argument("--dem", type=Path, required=True)
    parser.add_argument("--bbox", nargs=4, type=float, metavar=("WEST", "SOUTH", "EAST", "NORTH"), required=True)
    parser.add_argument("--step-metres", type=float, default=30.)
    parser.add_argument("--osm-source")
    parser.add_argument("--elevation-source")
    parser.add_argument("--elevation-credit")
    parser.add_argument("--island-outline", type=Path, help="WGS84 GeoJSON; import its largest polygon and surround it with water")
    parser.add_argument("--outline-source")
    args = parser.parse_args()
    prepare(args.output, args.osm, args.dem, args.bbox, args.step_metres, args.osm_source, args.elevation_source, args.elevation_credit, args.island_outline, args.outline_source)
