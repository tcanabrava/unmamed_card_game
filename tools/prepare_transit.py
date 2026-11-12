#!/usr/bin/env python3
"""Prepare directional bus/tram service links from the cached OSM route relations.
No network, timetable, travel-time or fare claims. Incomplete route links are omitted.
"""
import collections,hashlib,json,math
from pathlib import Path
from generate_playable_city import dijkstra,dist
ROOT=Path(__file__).resolve().parents[1]
def main():
    import osmium
    manifest=json.loads((ROOT/'real_maps/sources.json').read_text());real=json.loads((ROOT/'real_maps/luxembourg.json').read_text())
    raw=ROOT/'real_maps/raw/luxembourg.osm.pbf'
    with raw.open('rb') as f:
        if hashlib.file_digest(f,'sha256').hexdigest()!=manifest['osm_sha256']:raise ValueError('OSM source checksum mismatch')
    p=manifest['projection'];K=p['K'];shift=p['shift'];scale=real['vertical_scale']
    def project(lon,lat):return [round((lon-p['lon0'])*K-shift[0],3),round((p['lat0']-lat)*K*p['y_scale']-shift[1],3)]
    def inside(q):return all(real['origin'][i]<=q[i]<=real['origin'][i]+([real['width'],real['height']][i]-1)*real['step'] for i in range(2))
    relations=[];wanted_ways=set();wanted_nodes=set()
    class Relations(osmium.SimpleHandler):
        def relation(self,r):
            t=dict(r.tags)
            if t.get('type')!='route' or t.get('route') not in {'bus','tram'} or t.get('fixme') or t.get('state') in {'proposed','construction'}:return
            members=[(m.type,m.ref,m.role) for m in r.members]
            stops=[]
            for i,(kind,ref,role) in enumerate(members):
                if kind=='n' and role.startswith('stop'):
                    platform=members[i+1] if i+1<len(members) and members[i+1][2].startswith('platform') else None
                    if platform and platform[0]!='n':platform=None
                    stops.append({'id':ref,'platform':platform[1] if platform else None,'board':'exit_only' not in role,'alight':'entry_only' not in role})
                    wanted_nodes.add(ref)
                    if platform:wanted_nodes.add(platform[1])
            if len(stops)<2:return
            ways=[(ref,role) for kind,ref,role in members if kind=='w' and role in {'','forward','backward'}]
            wanted_ways.update(ref for ref,_ in ways)
            relations.append({'id':r.id,'mode':t['route'],'ref':t.get('ref','?'),'name':t.get('name',t.get('ref','Service')),'stops':stops,'ways':ways})
    Relations().apply_file(str(raw))
    nodes={};ways={}
    class Geometry(osmium.SimpleHandler):
        def node(self,n):
            if n.id in wanted_nodes:nodes[n.id]={'position':project(n.lon,n.lat),'name':n.tags.get('name','Unnamed stop')}
        def way(self,w):
            if w.id in wanted_ways:
                points=[(n.ref,project(n.lon,n.lat)) for n in w.nodes if n.location.valid()]
                ways[w.id]=(points,dict(w.tags))
    Geometry().apply_file(str(raw),locations=True,idx='flex_mem')
    services=[];omitted=0
    for r in sorted(relations,key=lambda r:r['id']):
        graph=collections.defaultdict(list);positions={}
        for ref,role in r['ways']:
            if ref not in ways:continue
            points,tags=ways[ref]
            direction=tags.get('oneway:bus',tags.get('oneway','no')) if r['mode']=='bus' else tags.get('oneway','no')
            if role=='backward' or direction=='-1':points=list(reversed(points))
            for (a,pa),(b,pb) in zip(points,points[1:]):
                if not inside(pa) or not inside(pb):continue
                positions[a]=pa;positions[b]=pb;length=dist(pa,pb)/scale
                graph[a].append((b,length,0))
                if role not in {'forward','backward'} and direction not in {'yes','1','-1','true'}:graph[b].append((a,length,0))
        stops=[]
        for stop in r['stops']:
            n=nodes.get(stop['id']);platform=nodes.get(stop['platform'])
            if not n:stops.append(None);continue
            access=platform['position'] if platform and dist(n['position'],platform['position'])<60. else n['position']
            stops.append({'osm_id':f'node/{stop["id"]}','platform_id':f'node/{stop["platform"]}' if platform else None,'name':platform['name'] if platform else n['name'],'position':n['position'],'access':access,'board':stop['board'],'alight':stop['alight']})
        rides=[]
        for i,(a,b) in enumerate(zip(r['stops'],r['stops'][1:])):
            if stops[i] is None or stops[i+1] is None or not inside(stops[i]['access']) or not inside(stops[i+1]['access']) or a['id'] not in graph or b['id'] not in positions:omitted+=1;continue
            costs,previous=dijkstra(graph,a['id'])
            if b['id'] not in costs:omitted+=1;continue
            path=[b['id']];at=b['id']
            while at!=a['id']:at=previous[at][0];path.append(at)
            path.reverse()
            other_stops={stop['id'] for stop in r['stops']}-{a['id'],b['id']}
            if any(n in other_stops for n in path[1:-1]):omitted+=1;continue
            if len(path)>1:rides.append({'a':i,'b':i+1,'points':[positions[n] for n in path],'metres':round(costs[b['id']])})
        if rides:services.append({'osm_relation':r['id'],'mode':r['mode'],'ref':r['ref'],'name':r['name'],'stops':stops,'rides':rides})
    result={'version':1,'osm_sha256':manifest['osm_sha256'],'prepared_sha256':manifest['prepared_sha256'],'boarding_effort_m':750,'ride_distance_divisor':5,'services':services,'omitted_incomplete_links':omitted,'note':'Static OSM service connectivity. No timetables, waiting times, live availability or fares.'}
    (ROOT/'real_maps/transit_source.json').write_text(json.dumps(result,separators=(',',':'),ensure_ascii=False)+'\n')
    print(f'{len(services)} services; {sum(len(s["rides"]) for s in services)} directional stop links; {omitted} incomplete/out-of-crop links omitted')
if __name__=='__main__':main()
