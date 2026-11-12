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
