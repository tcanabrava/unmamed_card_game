#!/usr/bin/env python3
"""Extract walking topology and building identities from the cached OSM snapshot; no downloads."""
import hashlib, json, math
from pathlib import Path
ROOT=Path(__file__).resolve().parents[1]
def walkable(tags):
    highway=tags.get('highway')
    if not highway or highway in {'construction','proposed','motorway','motorway_link','trunk','trunk_link'}: return False
    foot=tags.get('foot')
    if foot in {'no','private','use_sidepath'}: return False
    if foot not in {'yes','designated','permissive'} and (tags.get('access') in {'no','private','customers'} or highway=='cycleway'): return False
    return tags.get('tunnel')!='yes'
def main():
    import osmium
    source=json.loads((ROOT/'real_maps/sources.json').read_text())
    real_path=ROOT/'real_maps/luxembourg.json'
    if hashlib.sha256(real_path.read_bytes()).hexdigest()!=source['prepared_sha256']:
        raise ValueError('prepared GIS cache disagrees with sources.json')
    raw_path=ROOT/'real_maps/raw/luxembourg.osm.pbf'
    with raw_path.open('rb') as raw:
        if hashlib.file_digest(raw,'sha256').hexdigest()!=source['osm_sha256']:
            raise ValueError('raw OSM cache disagrees with sources.json')
    real=json.loads(real_path.read_text())
    projection=source['projection']; K=projection['K'];shift=projection['shift']
    def project(lon,lat):return [round((lon-projection['lon0'])*K-shift[0],3),round((projection['lat0']-lat)*K*projection['y_scale']-shift[1],3)]
    def inside(p):return all(real['origin'][i]<=p[i]<=real['origin'][i]+([real['width'],real['height']][i]-1)*real['step'] for i in range(2))
    roads=[];buildings=[];entrances=[];rail_barriers=[]
    class Handler(osmium.SimpleHandler):
        def node(self,node):
            tags=dict(node.tags)
            if tags.get('entrance') in {'yes','main','staircase'} and tags.get('access') not in {'no','private'}:
                p=project(node.location.lon,node.location.lat)
                if inside(p):entrances.append({'id':node.id,'position':p,'main':tags['entrance']=='main'})
        def way(self,way):
            tags=dict(way.tags)
            if not walkable(tags) and tags.get('railway') not in {'rail','light_rail','tram'}:return
            nodes=[(n.ref,project(n.lon,n.lat)) for n in way.nodes if n.location.valid()]
            if tags.get('railway') in {'rail','light_rail','tram'} and tags.get('tunnel')!='yes':
                rail_barriers.extend([[pa,pb] for (_,pa),(_,pb) in zip(nodes,nodes[1:]) if inside(pa) and inside(pb)])
            if not walkable(tags):return
            for (a,pa),(b,pb) in zip(nodes,nodes[1:]):
                if inside(pa) and inside(pb) and a!=b:
                    roads.append({'a':a,'b':b,'pa':pa,'pb':pb,'way':way.id,'highway':tags['highway'],'bridge':tags.get('bridge') in {'yes','viaduct'}})
        def area(self,area):
            tags=dict(area.tags)
            if tags.get('building') in {None,'no'}:return
            rings=[]
            for outer in area.outer_rings():
                ring=[project(n.lon,n.lat) for n in outer if n.location.valid()][:-1]
                if len(ring)<3 or not all(inside(p) for p in ring):continue
                holes=[[project(n.lon,n.lat) for n in inner][:-1] for inner in area.inner_rings(outer)]
                identifier=('way/' if area.from_way() else 'relation/')+str(area.orig_id())
                buildings.append({'id':identifier,'rings':[ring]+holes,'tags':{k:v for k,v in tags.items() if k in {'name','building','amenity','shop','tourism','addr:street','addr:housenumber'}}})
    Handler().apply_file(str(ROOT/'real_maps/raw/luxembourg.osm.pbf'),locations=True,idx='flex_mem')
    result={'version':1,'osm_sha256':source['osm_sha256'],'prepared_sha256':source['prepared_sha256'],'scale':real['vertical_scale'],'rail_barriers':rail_barriers,'entrances':entrances,'roads':roads,'buildings':sorted(buildings,key=lambda b:b['id'])}
    (ROOT/'real_maps/playable_source.json').write_text(json.dumps(result,separators=(',',':'),ensure_ascii=False)+'\n')
    print(f'{len(roads)} walking segments; {len(buildings)} building footprints')
if __name__=='__main__':main()
