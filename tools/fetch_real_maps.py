#!/usr/bin/env python3
"""Cache public Luxembourg GIS inputs and prepare the offline build input.

Run with the packages in tools/gis-requirements.txt. Network is used only by
this explicit preparation step, never by Cargo or the running game.
"""
import argparse
import hashlib
import json
import math
import os
from pathlib import Path
import urllib.request

ROOT = Path(__file__).resolve().parents[1]
DATA = ROOT / 'real_maps'
RAW = DATA / 'raw'
CATALOG = 'https://data.public.lu/api/1/datasets/lidar-2024-releve-3d-du-territoire-luxembourgeois/'
OSM = 'https://download.geofabrik.de/europe/luxembourg-latest.osm.pbf'
K, LAT0, LON0 = 30000., 49.652, 6.080


def download(url, target, refresh=False):
    if target.exists() and not refresh:
        return
    temporary = target.with_suffix(target.suffix + '.part')
    with urllib.request.urlopen(url, timeout=180) as source, temporary.open('wb') as dest:
        import shutil
        shutil.copyfileobj(source, dest)
    temporary.replace(target)


def extract_geometry(osm_path, project, inside, scale):
    import osmium

    roads, buildings, places, land = [], [], [], []
    def numeric(value, default):
        try:
            return float(str(value).split(';')[0].removesuffix(' m').replace(',','.'))
        except (TypeError,ValueError):
            return default
    def place(tags,p,identifier):
        if inside(p) and tags.get('name') and any(k in tags for k in ['amenity','shop','tourism','public_transport']):
            places.append({'id':identifier,'name':tags['name'],'position':p,'kind':tags.get('amenity',tags.get('shop',tags.get('tourism','transport')))})
    class Handler(osmium.SimpleHandler):
        def node(self,node):
            place(dict(node.tags),project(node.location.lon,node.location.lat),f'node/{node.id}')
        def way(self,way):
            tags=dict(way.tags)
            highway=tags.get('highway')
            railway=tags.get('railway')
            if not highway and railway not in ['rail','tram','light_rail']:
                return
            if highway in ['proposed','construction'] or tags.get('tunnel')=='yes':
                return
            points=[project(n.lon,n.lat) for n in way.nodes if n.location.valid()]
            if len(points)<2:
                return
            default={'motorway':14,'trunk':12,'primary':10,'secondary':8,'tertiary':7,'residential':5.5,
                     'service':3,'footway':1.8,'path':1.5,'steps':1.8,'cycleway':2.5}.get(highway,4)
            road_width=max(0.5,min(30,numeric(tags.get('width'),default)))*scale
            for a,b in zip(points,points[1:]):
                if inside(a) and inside(b):
                    roads.append({'a':a,'b':b,'width':round(road_width,3),'bridge':tags.get('bridge') in ['yes','viaduct']})
            if points:
                place(tags,points[len(points)//2],f'way/{way.id}')
        def area(self,area):
            tags=dict(area.tags)
            kind=('building' if tags.get('building') not in [None,'no'] else
                  'water' if tags.get('natural')=='water' or tags.get('water') else
                  'forest' if tags.get('natural')=='wood' or tags.get('landuse')=='forest' else
                  'park' if tags.get('leisure') in ['park','garden'] else None)
            if not kind:
                return
            for outer in area.outer_rings():
                ring=[project(n.lon,n.lat) for n in outer if n.location.valid()]
                if len(ring)<4 or not all(inside(p) for p in ring):
                    continue
                rings=[ring[:-1]]
                rings.extend([[project(n.lon,n.lat) for n in inner][:-1] for inner in area.inner_rings(outer)])
                if kind=='building':
                    levels=numeric(tags.get('building:levels'),3)
                    height_m=max(2.,min(300.,numeric(tags.get('height'),levels*3.)))
                    buildings.append({'rings':rings,'height':round(height_m*scale,3),'tone':area.orig_id()%4})
                    place(tags,ring[0],f'area/{area.orig_id()}')
                else:
                    land.append({'kind':kind,'rings':rings})
    handler=Handler()
    handler.apply_file(str(osm_path),locations=True,idx='flex_mem')
    return roads, buildings, places, land


def prepare(refresh=False):
    import numpy as np
    import rasterio
    from rasterio.transform import from_bounds
    from rasterio.vrt import WarpedVRT
    from rasterio.enums import Resampling
    RAW.mkdir(parents=True, exist_ok=True)
    download(CATALOG, RAW / 'lidar-2024-catalog.json', refresh)
    download(OSM, RAW / 'luxembourg.osm.pbf', refresh)
    city = json.loads((ROOT / 'real_maps/legacy_game_city.json').read_text())
    centre = next(d['pos'] for d in city['districts'] if d['id'] == 'ville_haute')
    shift = [(6.1300-LON0)*K-centre[0], (LAT0-49.6110)*K*1.54-centre[1]]
    origin = [min(n['pos'][i] for n in city['nodes'])-450 for i in range(2)]
    end = [max(n['pos'][i] for n in city['nodes'])+450 for i in range(2)]
    step = 12.
    width, height = [math.ceil((end[i]-origin[i])/step)+1 for i in range(2)]
    end = [origin[0]+step*(width-1), origin[1]+step*(height-1)]
    def project(lon, lat):
        return [round((lon-LON0)*K-shift[0], 3), round((LAT0-lat)*K*1.54-shift[1], 3)]
    def inside(p):
        return all(origin[i] <= p[i] <= end[i] for i in range(2))
    west = LON0+(origin[0]+shift[0])/K
    east = LON0+(end[0]+shift[0])/K
    north = LAT0-(origin[1]+shift[1])/(K*1.54)
    south = LAT0-(end[1]+shift[1])/(K*1.54)
    # DTM grid samples sit at the endpoints, not at half a cell offset.
    dx=(east-west)/(width-1);dy=(north-south)/(height-1)
    transform = from_bounds(west-dx/2, south-dy/2, east+dx/2, north+dy/2, width, height)
    catalog = json.loads((RAW / 'lidar-2024-catalog.json').read_text())
    dtm_url = next(r['url'] for r in catalog['resources'] if r['title']=='mnt-cog-lidar2024.tif')
    crop=RAW/'luxembourg-dtm.tif'
    if not crop.exists() or refresh:
        # COG range requests and overviews fetch only the city crop, not 40 GB.
        with rasterio.Env(GDAL_DISABLE_READDIR_ON_OPEN='EMPTY_DIR', GDAL_HTTP_TIMEOUT='90'):
            with rasterio.open(dtm_url) as source:
                with WarpedVRT(source, crs='EPSG:4326', transform=transform, width=width, height=height,
                               resampling=Resampling.bilinear, nodata=-9999.) as vrt:
                    heights=vrt.read(1)
        with rasterio.open(crop,'w',driver='GTiff',width=width,height=height,count=1,
                           dtype='float32',crs='EPSG:4326',transform=transform,nodata=-9999.,compress='deflate') as dest:
            dest.write(heights.astype('float32'),1)
    with rasterio.open(crop) as source:
        if source.shape!=(height,width) or not source.transform.almost_equals(transform):
            raise ValueError('Cached DTM registration changed; run with --refresh')
        elevations=source.read(1)
    valid=np.isfinite(elevations)&(elevations>0)&(elevations<1000)
    if not valid.all():
        raise ValueError(f'DTM has {int((~valid).sum())} missing cells in the game extent; refusing fabricated elevations')
    scale=K/(111320.*math.cos(math.radians(49.61)))
    roads, buildings, places, land = extract_geometry(RAW/'luxembourg.osm.pbf', project, inside, scale)
    result={'version':1,'origin':origin,'step':step,'width':width,'height':height,
            'heights_m':[round(float(v),2) for v in elevations.flat],
            'vertical_scale':scale,'datum_m':float(np.floor(elevations.min()/10)*10),
            'roads':roads,'buildings':buildings,'places':places,'land':land}
    encoded=json.dumps(result,separators=(',',':'),ensure_ascii=False).encode()
    (DATA/'luxembourg.json').write_bytes(encoded)
    manifest={'schema':1,'projection':{'K':K,'lat0':LAT0,'lon0':LON0,'y_scale':1.54,'shift':shift},
              'bbox_wgs84':[west,south,east,north],'prepared_sha256':hashlib.sha256(encoded).hexdigest(),
              'elevation_source':dtm_url,'elevation_license':catalog['license'],
              'elevation_crop_sha256':hashlib.sha256(crop.read_bytes()).hexdigest(),
              'osm_source':OSM,'osm_license':'ODbL-1.0','osm_sha256':hashlib.file_digest((RAW/'luxembourg.osm.pbf').open('rb'),'sha256').hexdigest(),
              'counts':{k:len(result[k]) for k in ['roads','buildings','places','land']},
              'elevation_range_m':[float(elevations.min()),float(elevations.max())],
              'note':'Visual layers are georeferenced. Existing gameplay locations remain approximate; southern board locations were compressed by the original generator.'}
    (DATA/'sources.json').write_text(json.dumps(manifest,indent=2)+'\n')
    print(json.dumps(manifest,indent=2))

if __name__=='__main__':
    parser=argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--refresh',action='store_true',help='explicitly replace cached source snapshots')
    prepare(parser.parse_args().refresh)
