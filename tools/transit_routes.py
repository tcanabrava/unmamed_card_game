"""Offline multimodal routing over walking streets and directional OSM services."""
import math
from generate_playable_city import dijkstra,dist,project

def boarding_targets(transit,roads,grid,obstacles,cell=30.):
    targets=[];known={};aliases={}
    for si,service in enumerate(transit['services']):
        used={i for ride in service['rides'] for i in [ride['a'],ride['b']]}
        for i in sorted(used):
            stop=service['stops'][i]
            if stop is None:continue
            key=stop['platform_id'] or stop['osm_id']
            if key not in known:
                p=stop['access'];gx,gy=math.floor(p[0]/cell),math.floor(p[1]/cell);best=None
                indices={edge for x in range(gx-1,gx+2) for y in range(gy-1,gy+2) for edge in grid[x,y]}
                for edge in indices:
                    road=roads[edge];q,t=project(p,road['pa'],road['pb']);gap=dist(p,q)
                    if gap<=12. and (best is None or (gap,edge)<(best[0],best[1])) and obstacles.clear(p,q,[[]]):best=(gap,edge,q,t,p)
                known[key]=None
                if best is not None:
                    known[key]='@'+key
                    targets.append({'id':'@'+key,'best':best,'stop':stop})
            if known[key] is not None:aliases[si,i]=known[key]
    return targets,aliases

def multimodal(graph,network,endpoints,nodes,transit,aliases,board_endpoints,scale,walking_distances):
    # Road edge ids are nonnegative; boarding/alighting and ride edges carry typed ids.
    combined={n:list(edges) for n,edges in graph.items()};vehicle_nodes={};rides=[]
    for si,service in enumerate(transit['services']):
        for index in sorted({i for r in service['rides'] for i in [r['a'],r['b']]}):
            node=-(3000000+len(vehicle_nodes));vehicle_nodes[si,index]=node;combined[node]=[]
            key=aliases.get((si,index));stop=service['stops'][index]
            if key in board_endpoints:
                street=board_endpoints[key]
                if stop['board']:combined[street].append((node,transit['boarding_effort_m'],('board',si)))
                if stop['alight']:combined[node].append((street,0.,('alight',si)))
        for r in service['rides']:
            points=r['points'];metres=sum(dist(a,b)/scale for a,b in zip(points,points[1:]))
            ride=len(rides);rides.append({'line':service['ref'],'mode':service['mode'],'osm_relation':service['osm_relation'],'from_stop':service['stops'][r['a']]['name'],'to_stop':service['stops'][r['b']]['name'],'from_access':service['stops'][r['a']]['access'],'to_access':service['stops'][r['b']]['access'],'points':points,'metres':math.ceil(metres)})
            combined[vehicle_nodes[si,r['a']]].append((vehicle_nodes[si,r['b']],metres/transit['ride_distance_divisor'],('ride',ride)))
    journeys=[];retained=set()
    for a in nodes:
        costs,previous=dijkstra(combined,endpoints[a['id']])
        for b in nodes:
            if a['id']==b['id']:continue
            at=endpoints[b['id']]
            if at not in costs or math.ceil(costs[at])>=walking_distances[a['id']][b['id']]:continue
            path=[]
            while at!=endpoints[a['id']]:at,edge=previous[at];path.append(edge)
            path.reverse();legs=[];walk=0.;ride_m=0;boardings=0
            for edge in path:
                if isinstance(edge,int):
                    retained.add(edge);walk+=dist(network[edge]['a'],network[edge]['b'])/scale
                    if not legs or legs[-1]['type']!='walk':legs.append({'type':'walk','roads':[]})
                    legs[-1]['roads'].append(edge)
                elif edge[0]=='ride':
                    r=rides[edge[1]];ride_m+=r['metres']
                    if not legs or legs[-1]['type']!='ride' or rides[legs[-1]['rides'][-1]]['osm_relation']!=r['osm_relation']:legs.append({'type':'ride','rides':[]})
                    legs[-1]['rides'].append(edge[1])
                elif edge[0]=='board':boardings+=1
            if boardings:
                journeys.append({'a':a['id'],'b':b['id'],'effort_m':math.ceil(costs[endpoints[b['id']]]),'walk_m':math.ceil(walk),'ride_m':ride_m,'boardings':boardings,'legs':legs})
    return {'boarding_effort_m':transit['boarding_effort_m'],'ride_distance_divisor':transit['ride_distance_divisor'],'rides':rides,'journeys':journeys},retained
