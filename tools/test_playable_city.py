"""Small source-topology regressions; run with python -m unittest discover -s tools."""
import unittest
from generate_playable_city import dijkstra, project, roof_point, inside, clear_connector
from prepare_playable_source import walkable
class WalkingTopologyTests(unittest.TestCase):
    def test_railways_and_restricted_roads_are_not_walking_connections(self):
        for tags in [{'railway':'rail'},{'highway':'motorway'},{'highway':'footway','foot':'no'},{'highway':'service','access':'private'},{'highway':'cycleway'}]:
            self.assertFalse(walkable(tags))
        self.assertTrue(walkable({'highway':'footway'}))
        self.assertTrue(walkable({'highway':'residential'}))
        self.assertTrue(walkable({'highway':'cycleway','foot':'yes'}))
    def test_crossing_lines_are_not_junctions_without_a_shared_source_node(self):
        graph={1:[(2,10.,0)],2:[(1,10.,0)],3:[(4,10.,1)],4:[(3,10.,1)]}
        distances,_=dijkstra(graph,1)
        self.assertNotIn(3,distances)
    def test_shortest_street_route_skips_an_intermediate_destination(self):
        graph={0:[(1,10.,0),(2,50.,2)],1:[(0,10.,0),(2,10.,1)],2:[(1,10.,1),(0,50.,2)]}
        distances,prev=dijkstra(graph,0)
        self.assertEqual(distances[2],20.)
        self.assertEqual(prev[2],(1,1))
        self.assertEqual(project([5.,4.],[0.,0.],[10.,0.]),([5.,0.],0.5))

    def test_roof_marker_avoids_courtyards(self):
        rings=[[[0.,0.],[10.,0.],[10.,10.],[0.,10.]],[[3.,3.],[7.,3.],[7.,7.],[3.,7.]]]
        p=roof_point(rings)
        self.assertTrue(inside(p,rings[0]))
        self.assertFalse(inside(p,rings[1]))

    def test_estimated_access_rejects_building_water_and_rail_crossings(self):
        own=[[[0.,0.],[2.,0.],[2.,2.],[0.,2.]]]
        obstacle=[[[3.,0.],[4.,0.],[4.,2.],[3.,2.]]]
        self.assertFalse(clear_connector([2.,1.],[5.,1.],own,[obstacle],[]))
        self.assertFalse(clear_connector([2.,1.],[5.,1.],own,[],[[[3.,0.],[3.,2.]]]))
        self.assertFalse(clear_connector([0.,1.],[5.,1.],own,[],[]))
        self.assertTrue(clear_connector([2.,1.],[5.,1.],own,[],[]))
        self.assertTrue(clear_connector([2.,1.],[2.,1.],own,[],[]))

class TransitRoutingTests(unittest.TestCase):
    def fixture(self,board=True):
        from transit_routes import multimodal
        roads=[{'a':[0.,0.],'b':[100.,0.]},{'a':[100.,0.],'b':[5100.,0.]},{'a':[5100.,0.],'b':[5200.,0.]}]
        graph={0:[(1,100.,0)],1:[(0,100.,0),(2,5000.,1)],2:[(1,5000.,1),(3,100.,2)],3:[(2,100.,2)]}
        service={'osm_relation':123,'mode':'bus','ref':'X','stops':[{'name':'A','access':[100.,0.],'board':board,'alight':True},{'name':'B','access':[5100.,0.],'board':True,'alight':True}],'rides':[{'a':0,'b':1,'points':[[100.,0.],[5100.,0.]]}]}
        source={'boarding_effort_m':750,'ride_distance_divisor':5,'services':[service]}
        return multimodal(graph,roads,{'a':0,'b':3},[{'id':'a'},{'id':'b'}],source,{(0,0):'@a',(0,1):'@b'},{'@a':1,'@b':2},1.,{'a':{'a':0,'b':5200},'b':{'a':5200,'b':0}})
    def test_transit_is_directional_and_charges_boarding_and_walking(self):
        network,retained=self.fixture()
        self.assertEqual(len(network['journeys']),1)
        journey=network['journeys'][0]
        self.assertEqual((journey['a'],journey['b']),('a','b'))
        self.assertEqual(journey['effort_m'],1950)
        self.assertEqual(journey['walk_m'],200)
        self.assertEqual(journey['boardings'],1)
        self.assertEqual(retained,{0,2})
    def test_exit_only_stop_cannot_be_used_for_boarding(self):
        self.assertEqual(self.fixture(False)[0]['journeys'],[])
