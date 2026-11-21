#!/usr/bin/env python3
"""Bake building destinations, pedestrian connections and distance tables offline.

Only the Python standard library is needed after prepare_playable_source.py.
The map seed selects a reproducible catalogue at build time, separately from game dice.
"""
import argparse, collections, hashlib, heapq, json, math, re, shutil
from pathlib import Path
ROOT=Path(__file__).resolve().parents[1]
def dist(a,b):return math.dist(a,b)
def project(p,a,b):
    d=[b[i]-a[i] for i in range(2)];den=sum(x*x for x in d)
    t=max(0.,min(1.,sum((p[i]-a[i])*d[i] for i in range(2))/den)) if den else 0.
    return [a[i]+d[i]*t for i in range(2)],t
def inside(p,ring):
    result=False
    for a,b in zip(ring,ring[1:]+ring[:1]):
        if (a[1]>p[1])!=(b[1]>p[1]) and p[0]<(b[0]-a[0])*(p[1]-a[1])/(b[1]-a[1])+a[0]:result=not result
    return result
def proper_cross(a,b,c,d):
    def orient(a,b,c):return (b[0]-a[0])*(c[1]-a[1])-(b[1]-a[1])*(c[0]-a[0])
    return orient(a,b,c)*orient(a,b,d)<-1e-9 and orient(c,d,a)*orient(c,d,b)<-1e-9

def solid(p,rings):return inside(p,rings[0]) and not any(inside(p,h) for h in rings[1:])

def clear_connector(a,b,own,polygons,rails):
    if dist(a,b)<1e-6:return True
    probes=[[a[i]+(b[i]-a[i])*t for i in range(2)] for t in [.01,.25,.5,.75,.99]]
    if any(solid(p,own) for p in probes) or any(proper_cross(a,b,c,d) for ring in own for c,d in zip(ring,ring[1:]+ring[:1])):return False
    for rings in polygons:
        if rings is own:continue
        if any(solid(p,rings) for p in probes):return False
        if any(proper_cross(a,b,c,d) for ring in rings for c,d in zip(ring,ring[1:]+ring[:1])):return False
    return not any(proper_cross(a,b,c,d) for c,d in rails)

class ObstacleIndex:
    def __init__(self,polygons,rails,cell=30.):
        self.cell=cell;self.polygons=polygons;self.rails=rails;self.grid=collections.defaultdict(set)
        for kind,items in [('p',polygons),('r',rails)]:
            for i,item in enumerate(items):
                points=item[0] if kind=='p' else item
                for key in self.keys([min(p[j] for p in points) for j in range(2)],[max(p[j] for p in points) for j in range(2)]):self.grid[key].add((kind,i))
    def keys(self,a,b):
        return [(x,y) for x in range(math.floor(min(a[0],b[0])/self.cell),math.floor(max(a[0],b[0])/self.cell)+1) for y in range(math.floor(min(a[1],b[1])/self.cell),math.floor(max(a[1],b[1])/self.cell)+1)]
    def clear(self,a,b,own):
        items=set().union(*(self.grid[key] for key in self.keys(a,b)))
        return clear_connector(a,b,own,[self.polygons[i] for k,i in items if k=='p'],[self.rails[i] for k,i in items if k=='r'])

def roof_point(rings):
    ring=rings[0];centre=[sum(p[i] for p in ring)/len(ring) for i in range(2)]
    if inside(centre,ring) and not any(inside(centre,hole) for hole in rings[1:]):return centre
    # Place the marker inside a filled scanline interval, avoiding courtyards and concave gaps.
    y=(min(p[1] for p in ring)+max(p[1] for p in ring))/2+1e-7
    xs=sorted(a[0]+(y-a[1])*(b[0]-a[0])/(b[1]-a[1]) for r in rings for a,b in zip(r,r[1:]+r[:1]) if (a[1]>y)!=(b[1]>y))
    spans=[(b-a,[(a+b)/2,y]) for a,b in zip(xs,xs[1:]) if inside([(a+b)/2,y],ring) and not any(inside([(a+b)/2,y],h) for h in rings[1:])]
    if not spans:raise ValueError('building has no interior marker position')
    return max(spans)[1]

def dijkstra(graph,start):
    costs={start:0.};prev={};heap=[(0.,start)]
    while heap:
        cost,node=heapq.heappop(heap)
        if cost!=costs[node]:continue
        for other,length,edge in graph[node]:
            value=cost+length
            if value<costs.get(other,math.inf):costs[other]=value;prev[other]=(node,edge);heapq.heappush(heap,(value,other))
    return costs,prev

PURPOSES = {
    'restaurant':'restaurant','fast_food':'restaurant','cafe':'restaurant','bar':'bar','pub':'bar',
    'university':'university','college':'university','school':'university','supermarket':'restaurant',
    'train_station':'hub','office':'job','commercial':'job','retail':'job','apartments':'residence',
    'residential':'residence','house':'cheap_residence','dormitory':'residence',
}


def pois_in_building(rings, grid, cell):
    ring = rings[0]
    low = [math.floor(min(p[axis] for p in ring) / cell) for axis in range(2)]
    high = [math.floor(max(p[axis] for p in ring) / cell) for axis in range(2)]
    for x in range(low[0], high[0] + 1):
        for y in range(low[1], high[1] + 1):
            for place in grid[x, y]:
                if solid(place['position'], rings):
                    yield place


def write_campaign(template, output, city_id, city_name):
    output.mkdir(parents=True, exist_ok=True)
    (output/'maps').mkdir(exist_ok=True)
    for file in template.glob('*.json'):
        shutil.copyfile(file, output/file.name)
    for file in (template/'maps').glob('*.json'):
        chapter = json.loads(file.read_text())
        chapter['city'] = city_id
        chapter['intro'] = f'Continue your student campaign in {city_name}.'
        (output/'maps'/file.name).write_text(json.dumps(chapter, indent=2) + '\n')


def generate(seed=1867, check=False, city_dir=None, output=None, city_id=None, city_name=None):
    custom = city_dir is not None
    source_dir = city_dir if custom else ROOT/'real_maps'
    template = ROOT/'assets/data'
    output = output if custom else template
    source=json.loads((source_dir/'playable_source.json').read_text());scale=source['scale']
    manifest=json.loads((source_dir/'sources.json').read_text())
    if any(source.get(k)!=manifest[k] for k in ['osm_sha256','prepared_sha256']):
        raise ValueError('playable source registration is stale; rerun prepare_playable_source.py')
    legacy=json.loads((ROOT/'real_maps/legacy_game_city.json').read_text())
    real_path=source_dir/('terrain.json' if custom else 'luxembourg.json')
    real=json.loads(real_path.read_text())
    districts = legacy['districts']
    if custom:
        if output.resolve() == template.resolve():
            raise ValueError('choose a separate directory for the generated campaign')
        crop_centre = [real['origin'][i] + (real[k]-1)*real['step']/2 for i,k in enumerate(('width','height'))]
        districts = [{'id':'district','name':city_name,'pos':crop_centre,'style':'urban'}]
    heights={tuple(b['rings'][0][0]):b['height'] for b in real['buildings']}
    def elevation(p):
        x=max(0.,min(real['width']-1.,(p[0]-real['origin'][0])/real['step']));y=max(0.,min(real['height']-1.,(p[1]-real['origin'][1])/real['step']))
        x0=int(x);y0=int(y);x1=min(x0+1,real['width']-1);y1=min(y0+1,real['height']-1)
        at=lambda x,y:real['heights_m'][y*real['width']+x]
        z=(at(x0,y0)*(1-(x-x0))+at(x1,y0)*(x-x0))*(1-(y-y0))+(at(x0,y1)*(1-(x-x0))+at(x1,y1)*(x-x0))*(y-y0)
        return (z-real['datum_m'])*real['vertical_scale']
    anchors={} if custom else json.loads((ROOT/'real_maps/game_anchors.json').read_text())
    places={p['id']:p for p in real['places']}
    roads=source['roads'];graph=collections.defaultdict(list);positions={}
    for i,r in enumerate(roads):
        length=dist(r['pa'],r['pb'])/scale
        for a,b in [(r['a'],r['b']),(r['b'],r['a'])]:graph[a].append((b,length,i))
        positions[r['a']]=r['pa'];positions[r['b']]=r['pb']
    remaining=set(graph);components=[]
    while remaining:
        start=min(remaining);component={start};q=[start];remaining.remove(start)
        while q:
            for n,_,_ in graph[q.pop()]:
                if n in remaining:remaining.remove(n);component.add(n);q.append(n)
        components.append(component)
    if not components:
        raise ValueError('crop has no connected walking streets')
    component=max(components,key=len)
    # Spatial buckets find nearby street segments without joining geometric crossings.
    grid=collections.defaultdict(list);cell=30.
    for i,r in enumerate(roads):
        if r['a'] not in component:continue
        for x in range(math.floor(min(r['pa'][0],r['pb'][0])/cell),math.floor(max(r['pa'][0],r['pb'][0])/cell)+1):
            for y in range(math.floor(min(r['pa'][1],r['pb'][1])/cell),math.floor(max(r['pa'][1],r['pb'][1])/cell)+1):grid[x,y].append(i)
    obstacles=ObstacleIndex([b['rings'] for b in source['buildings']]+[land['rings'] for land in real['land'] if land['kind']=='water'],source.get('rail_barriers',[]))
    candidates=[];rejected=0
    entrances={tuple(e['position']):e for e in source.get('entrances',[])}
    poi_grid = collections.defaultdict(list)
    if custom:
        for place in real['places']:
            x,y=place['position']
            poi_grid[math.floor(x/cell),math.floor(y/cell)].append(place)
    for building in source['buildings']:
        ring=building['rings'][0];best=None
        mapped=[entrances[tuple(p)] for p in ring if tuple(p) in entrances]
        groups=[('mapped_main',[e['position'] for e in mapped if e['main']]),('mapped',[e['position'] for e in mapped if not e['main']]),('estimated',[p for a,b in zip(ring,ring[1:]+ring[:1]) for p in (a,[(a[0]+b[0])/2,(a[1]+b[1])/2])])]
        access_kind='estimated'
        for kind,points in groups:
            for p in points:
                gx,gy=math.floor(p[0]/cell),math.floor(p[1]/cell)
                indices={i for x in range(gx-1,gx+2) for y in range(gy-1,gy+2) for i in grid[x,y]}
                for i in indices:
                    r=roads[i];q,t=project(p,r['pa'],r['pb']);gap=dist(p,q)
                    if gap<=12. and (best is None or (gap,i)<(best[0],best[1])):
                        if not obstacles.clear(p,q,building['rings']):rejected+=1;continue
                        best=(gap,i,q,t,p)
            if best is not None:access_kind=kind;break
        if best is None:continue
        centre=[sum(p[i] for p in ring)/len(ring) for i in range(2)]
        tags=building['tags']
        if custom:
            for place in pois_in_building(building['rings'], poi_grid, cell):
                use = PURPOSES.get(place['kind'])
                if use:
                    tags = {**tags, 'name': place['name'], 'amenity': place['kind']}
                    break
        kind=tags.get('amenity',tags.get('shop',tags.get('building','')))
        purpose=PURPOSES.get(kind,'job')
        name=tags.get('name');fictional=not bool(name) or (custom and kind not in PURPOSES)
        if not name:
            street=tags.get('addr:street','');number=tags.get('addr:housenumber','');address=f'{number} {street}'.strip()
            name=f'{purpose.replace("_"," ").title()} · {address or building["id"]} (game venue)'
        candidates.append({'source':building,'centre':centre,'best':best,'access_kind':access_kind,'kind':purpose,'name':name,'fictional':fictional})
    # Preserve only narrative references and reviewed landmarks, assigning each a unique real footprint.
    required=set(anchors)
    first_chapter = json.loads((template/'config.json').read_text())['maps'][0]
    start_id = json.loads((template/'maps'/f'{first_chapter}.json').read_text())['start']
    for path in (template/'maps').glob('*.json'):
        chapter=json.loads(path.read_text());required.update(chapter[k] for k in ['start','exit','police_start','politician_start']);required.update(chapter.get('enemies',{}))
    old={n['id']:n for n in legacy['nodes']}
    for kind in ['friend','residence','cheap_residence','abandoned','bridge','restaurant','job','university']:
        required.add(next(n['id'] for n in legacy['nodes'] if n['type']==kind))
    used=set();chosen=[]
    if len(candidates) < 150:
        raise ValueError(f'crop has only {len(candidates)} usable buildings; 150 are required for all difficulties')
    rank=lambda c:int.from_bytes(hashlib.sha256(f'{seed}:{c["source"]["id"]}'.encode()).digest()[:8],'big')
    if custom and not check:
        write_campaign(template, output, city_id, city_name)
        (output/'cities').mkdir(exist_ok=True)
        (output/'audits').mkdir(exist_ok=True)
    for identifier in sorted(required,key=lambda i:(i!='gare',i)):
        node=old[identifier];anchor=anchors.get(identifier)
        target=places[anchor['osm_id']]['position'] if anchor else node['pos']
        options=[c for c in candidates if c['source']['id'] not in used]
        # The station POI is on platforms: prefer an actual station building over nearby houses.
        if identifier=='gare' and not custom:
            stations=[c for c in options if c['source']['tags'].get('building')=='train_station' and dist(c['centre'],target)<200.]
            if stations:options=stations
        if custom:
            matching=[c for c in options if c['kind']==node['type']]
            c=min(matching or options, key=lambda item: (
                item['fictional'],
                dist(item['centre'], crop_centre) if identifier == start_id else 0.,
                rank(item),
            )).copy()
            c['fictional']=not matching or c['fictional']
            if c['fictional']:
                role=node['type'].replace('_',' ').title()
                tags=c['source']['tags']
                address=f'{tags.get("addr:housenumber", "")} {tags.get("addr:street", "")}'.strip()
                c['name']=f'{role} · {address or c["source"]["id"]} (game venue)'
        else:
            c=min(options,key=lambda c:(dist(c['centre'],target),c['source']['id'])).copy()
            c['name']='Local thesis office' if identifier=='belval' else node['name']
            c['fictional']=identifier!='gare'
        c['id']=identifier;c['kind']=node['type']
        used.add(c['source']['id']);chosen.append(c)
    # Each difficulty adds destinations to the previous one, with purpose and geographic diversity.
    pool=[c for c in candidates if c['source']['id'] not in used]
    pool.sort(key=rank)
    kinds=['residence','restaurant','job','bar','university','cheap_residence']
    while len(chosen)<150:
        kind=kinds[len(chosen)%len(kinds)];options=[c for c in pool if c['kind']==kind] or pool
        # Seeded shortlist, then spread across the city rather than clustering all shops downtown.
        c=max(options[:160],key=lambda c:min(dist(c['centre'],x['centre']) for x in chosen)).copy()
        c['id']='building_'+c['source']['id'].replace('/','_');chosen.append(c)
        pool=[x for x in pool if x['source']['id']!=c['source']['id']]
    from transit_routes import boarding_targets,multimodal
    transit_path=source_dir/'transit_source.json'
    transit=json.loads(transit_path.read_text()) if transit_path.exists() else None
    if transit and any(transit.get(k)!=source[k] for k in ['osm_sha256','prepared_sha256']):raise ValueError('transit source registration is stale')
    boards,aliases=boarding_targets(transit,roads,grid,obstacles) if transit else ([],{})
    for label,count in [('easy',50),('normal',100),('hard',150)]:
        selected=chosen[:count];splits=collections.defaultdict(list)
        targets=selected+[dict(c) for c in boards]
        for n,c in enumerate(targets):splits[c['best'][1]].append((c['best'][3],-(n+1) if n<count else -(1000000+n),c['best'][2]))
        network=[];g=collections.defaultdict(list);coords=dict(positions)
        def add(a,b,pa,pb,width=3.,bridge=False):
            if a==b or dist(pa,pb)<1e-6:return
            index=len(network);length=dist(pa,pb)/scale
            network.append({'a':pa,'b':pb,'width':width,'bridge':bridge});g[a].append((b,length,index));g[b].append((a,length,index));coords[a]=pa;coords[b]=pb
        for i,r in enumerate(roads):
            if r['a'] not in component:continue
            compact=[(0.,r['a'],r['pa'])]
            for t,n,p in sorted(splits[i]):
                if t<=1e-9: original=r['a']
                elif t>=1.-1e-9: original=r['b']
                elif dist(compact[-1][2],p)<1e-6: original=compact[-1][1]
                else: compact.append((t,n,p));original=n
                for c in targets:
                    if c['best'][1]==i and abs(c['best'][3]-t)<1e-9:c['_snap']=original
            compact.append((1.,r['b'],r['pb']))
            for (_,a,pa),(_,b,pb) in zip(compact,compact[1:]):add(a,b,pa,pb,3.,r.get('bridge',False))
        nodes=[];endpoints={};board_endpoints={}
        for n,c in enumerate(targets):
            access=c['best'][4];snapped=c.get('_snap',-(n+1) if n<count else -(1000000+n));endpoint=-(count+n+1) if n<count else -(2000000+n)
            if dist(access,c['best'][2])<1e-6:endpoint=snapped
            else:add(endpoint,snapped,access,c['best'][2],1.5)
            if n>=count:board_endpoints[c['id']]=endpoint;continue
            endpoints[c['id']]=endpoint
            district=min(districts,key=lambda d:dist(d['pos'],c['centre']))
            name=c['name']
            if c['fictional'] and c['id'] not in required:
                venue_label={'residence':'Student housing','cheap_residence':'Room to rent','job':'Student workplace','bar':'Neighbourhood bar','restaurant':'Neighbourhood kitchen','university':'Study centre'}.get(c['kind'],'Meeting place')
                name=f'{venue_label} · {district["name"]} {n+1}'
            nodes.append({'id':c['id'],'name':name,'type':c['kind'],'pos':roof_point(c['source']['rings']),'district':min(districts,key=lambda d:dist(d['pos'],c['centre']))['id'],
                'building':{'osm_id':c['source']['id'],'rings':c['source']['rings'],'access':access,'fictional':c['fictional'],'access_distance_m':round(c['best'][0]/scale),'access_kind':c['access_kind'],'entrance_osm_id':('node/'+str(entrances[tuple(access)]['id'])) if c['access_kind']!='estimated' else None,'street_way_id':roads[c['best'][1]]['way'],'access_z':elevation(access),'roof_z':max(elevation(p) for ring in c['source']['rings'] for p in ring)+heights.get(tuple(c['source']['rings'][0][0]),12.)}})
        routes=[];distances={};retained=set()
        for a in nodes:
            costs,previous=dijkstra(g,endpoints[a['id']]);distances[a['id']]={}
            for b in nodes:
                at=endpoints[b['id']]
                if at not in costs:raise ValueError(f'unreachable building {b["id"]}')
                distances[a['id']][b['id']]=math.ceil(costs[at])
                if a['id']>=b['id']:continue
                path=[]
                while at!=endpoints[a['id']]:at,edge=previous[at];path.append(edge)
                path.reverse();retained.update(path);routes.append({'a':a['id'],'b':b['id'],'roads':path})
        transit_network,extra=multimodal(g,network,endpoints,nodes,transit,aliases,board_endpoints,scale,distances) if transit else (None,set())
        retained.update(extra)
        # A local destination graph for actors: nearby neighbours plus a spanning tree.
        edges=set()
        for a in nodes:
            for b in sorted((b for b in nodes if b!=a),key=lambda b:(distances[a['id']][b['id']],b['id']))[:3]:edges.add(tuple(sorted([a['id'],b['id']])))
        connected={nodes[0]['id']}
        while len(connected)<count:
            _,a,b=min((distances[a][b['id']],a,b['id']) for a in connected for b in nodes if b['id'] not in connected)
            edges.add(tuple(sorted([a,b])));connected.add(b)
        indices={old:new for new,old in enumerate(sorted(retained))}
        for route in routes:route['roads']=[indices[i] for i in route['roads']]
        if transit_network:
            for journey in transit_network['journeys']:
                for leg in journey['legs']:
                    if leg['type']=='walk':leg['roads']=[indices[i] for i in leg['roads']]
        city=({'id':city_id,'name':city_name,'districts':districts} if custom else
              {k:v for k,v in legacy.items() if k not in {'nodes','edges'}})
        city.update(nodes=nodes,edges=[[*edge,'walk'] for edge in sorted(edges)],navigation={'seed':seed,'difficulty':label,'metres_per_point':750,'map_units_per_metre':scale,'distances_m':distances,'roads':[network[i] for i in sorted(retained)],'routes':routes,'transit':transit_network})
        slug=city_id if custom else 'luxembourg'
        suffix='' if label=='normal' else f'-{label}'
        dest=output/'cities'/f'{slug}{suffix}.json'
        encoded=json.dumps(city,separators=(',',':'),ensure_ascii=False,sort_keys=True)+'\n'
        if check:
            if dest.read_text()!=encoded:raise ValueError(f'{dest}: generated snapshot differs; regenerate it')
        elif not dest.exists() or dest.read_text()!=encoded:dest.write_text(encoded)
        audit={'difficulty':label,'preparation_seed':seed,'rejected_unsafe_connector_candidates':rejected,'mapped_entrances':sum(n['building']['access_kind']!='estimated' for n in nodes),'places':[{'id':n['id'],'building':n['building']['osm_id'],'entrance':n['building']['entrance_osm_id'],'access_kind':n['building']['access_kind'],'gap_m':n['building']['access_distance_m'],'review':n['building']['access_kind']=='estimated' or n['building']['access_distance_m']>15} for n in nodes]}
        audit_path=(output/'audits' if custom else source_dir)/f'access-audit-{label}.json'
        audit_json=json.dumps(audit,indent=2,ensure_ascii=False)+'\n'
        if check:
            if audit_path.read_text()!=audit_json:raise ValueError(f'{audit_path}: access audit differs')
        elif not audit_path.exists() or audit_path.read_text()!=audit_json:audit_path.write_text(audit_json)
        print(f'{label}: {count} buildings, {len(retained)} street/access segments, {len(routes)} walking routes, {len(transit_network["journeys"]) if transit_network else 0} faster transit journeys')
        for c in selected:c.pop('_snap',None)
    return chosen
if __name__=='__main__':
    parser=argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--seed',type=int,default=1867)
    parser.add_argument('--check',action='store_true',help='verify snapshots without writing')
    parser.add_argument('--city-dir',type=Path)
    parser.add_argument('--output',type=Path)
    parser.add_argument('--city-id')
    parser.add_argument('--city-name')
    args=parser.parse_args()
    custom=(args.city_dir,args.output,args.city_id,args.city_name)
    if any(custom) and not all(custom):
        parser.error('--city-dir, --output, --city-id and --city-name are required together')
    if args.city_id and not re.fullmatch('[a-z0-9][a-z0-9_-]*',args.city_id):
        parser.error('--city-id must contain only lowercase ASCII letters, digits, underscores or hyphens')
    generate(args.seed,args.check,*custom)
