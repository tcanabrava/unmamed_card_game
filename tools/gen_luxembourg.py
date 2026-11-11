#!/usr/bin/env python3
"""Generates real_maps/legacy_game_city.json — narrative references and GIS extent.

Like the original board game map: many small street-level nodes, grouped in
real neighbourhoods of Luxembourg City, linked by bus connections, with the
tram as an express line and the train down to Belval / Esch / Thionville.

Positions come from approximate real coordinates (lat/lon) of each
neighbourhood, so the layout looks like the real city. The output is
deterministic: running it twice gives the same file.

Edit the DISTRICTS / LINKS tables and re-run:
    python3 tools/gen_luxembourg.py
"""

import json
import math
import random
from pathlib import Path

OUT = Path(__file__).resolve().parent.parent / "real_maps/legacy_game_city.json"
SEED = 1867  # Treaty of London: Luxembourg becomes neutral.

# lat/lon → map pixels. One degree of latitude is ~1.54x one of longitude here.
K = 30000
LON0, LAT0 = 6.080, 49.652


def to_px(lat, lon):
    return [round((lon - LON0) * K), round((LAT0 - lat) * K * 1.54)]


# id, name, lat, lon, street nodes, radius (px), x-stretch, street names,
# special places [(id, name, type)]
DISTRICTS = [
    ("ville_haute", "Ville Haute", 49.6110, 6.1300, 6, 170, 1.2,
     ["Grand-Rue", "Rue Philippe II", "Boulevard Royal", "Place Guillaume II", "Rue du Fossé", "Côte d'Eich"],
     [("hamilius", "Hamilius (tram)", "hub"),
      ("place_armes", "Place d'Armes", "restaurant"),
      ("grand_rue", "Grand-Rue cafés", "restaurant")]),
    ("gare", "Gare", 49.6000, 6.1340, 6, 170, 1.2,
     ["Avenue de la Liberté", "Rue de Strasbourg", "Avenue de la Gare", "Rue Joseph Junck", "Rue du Fort Neipperg", "Rue de Hollerich"],
     [("gare", "Gare Centrale", "hub"),
      ("rue_strasbourg", "Rue de Strasbourg (bars)", "bar"),
      ("place_paris", "Place de Paris", "restaurant"),
      ("gare_rooms", "Room above a kebab shop", "residence"),
      ("gare_empty", "Empty shopfront, Rue Joseph Junck", "abandoned")]),
    ("bonnevoie", "Bonnevoie", 49.5965, 6.1460, 7, 190, 1.0,
     ["Rue de Bonnevoie", "Rue Auguste Charles", "Rue des Ardennes", "Rue du Cimetière", "Rue Pierre Krier", "Route de Thionville", "Rue Sigismond"],
     [("bonnevoie_couch", "Friend's Couch, Bonnevoie", "friend"),
      ("bonnevoie_rooms", "Rooms, Rue de Bonnevoie", "residence"),
      ("bonnevoie_cafe", "Café on Rue Auguste Charles", "bar")]),
    ("hollerich", "Hollerich", 49.5985, 6.1170, 6, 170, 1.2,
     ["Rue de Hollerich", "Route d'Esch", "Rue de Bouillon", "Rue de la Déportation", "Rue Michel Rodange", "Rue de Gasperich"],
     [("hollerich_warehouse", "Abandoned warehouse, Hollerich", "abandoned"),
      ("rotondes", "Rotondes", "bar"),
      ("hollerich_rooms", "Rooms, Route d'Esch", "residence")]),
    ("gasperich", "Gasperich", 49.5860, 6.1260, 6, 170, 1.1,
     ["Rue de Gasperich", "Rue Christophe Plantin", "Rue Jean Jaurès", "Boulevard Kockelscheuer", "Rue Henri Koch", "Rue de la Forêt"],
     [("gasperich_rooms", "Rooms, Gasperich", "residence"),
      ("ban_gasperich", "Ban de Gasperich offices", "job")]),
    ("cloche_dor", "Cloche d'Or", 49.5770, 6.1130, 5, 170, 1.2,
     ["Boulevard F.W. Raiffeisen", "Rue Eugène Ruppert", "Boulevard de Kockelscheuer", "Rue Jean Engling", "Rue Guillaume Kroll"],
     [("cloche_dor", "Cloche d'Or (new flats)", "residence"),
      ("cloche_offices", "Cloche d'Or office towers", "job"),
      ("cloche_mall", "Cloche d'Or shopping centre", "restaurant"),
      ("cloche_tram", "Tram: Stadion (Cloche d’Or)", "hub")]),
    ("cessange", "Cessange", 49.5890, 6.0990, 6, 160, 1.0,
     ["Rue de Cessange", "Route de Longwy", "Rue de Leudelange", "Rue Gaston Diderich", "Rue de Bettembourg", "Rue des Champs"],
     [("cessange_rooms", "Cheap rooms, Cessange", "cheap_residence")]),
    ("merl", "Merl", 49.6025, 6.1020, 6, 160, 1.0,
     ["Boulevard de Merl", "Rue de Merl", "Rue Charles Darwin", "Rue Nicolas Ries", "Rue Raymond Poincaré", "Allée Pierre de Mansfeld"],
     [("merl_rooms", "Rooms, Merl", "residence")]),
    ("belair", "Belair", 49.6110, 6.1120, 6, 160, 1.1,
     ["Avenue Gaston Diderich", "Rue de Strassen", "Val Sainte-Croix", "Rue Albert Unden", "Avenue du X Septembre", "Rue Jules Wilhelm"],
     [("belair_rooms", "Rooms, Belair", "residence"),
      ("belair_brasserie", "Brasserie, Avenue Gaston Diderich", "restaurant")]),
    ("limpertsberg", "Limpertsberg", 49.6215, 6.1230, 6, 160, 1.0,
     ["Avenue de la Faïencerie", "Avenue Pasteur", "Rue des Glacis", "Rue Ermesinde", "Rue Henri VII", "Avenue Victor Hugo"],
     [("limpertsberg", "Campus Limpertsberg", "university"),
      ("glacis", "Glacis (Schueberfouer grounds)", "bar"),
      ("limpertsberg_rooms", "Rooms, Limpertsberg", "residence")]),
    ("rollingergrund", "Rollingergrund", 49.6235, 6.1030, 5, 150, 1.2,
     ["Rue de Rollingergrund", "Rue de Bridel", "Rue Wurth-Paquet", "Rue des Sept Arpents", "Rue de la Vallée"],
     [("rollingergrund_house", "Empty house, Rollingergrund", "abandoned")]),
    ("muhlenbach", "Mühlenbach", 49.6325, 6.1140, 5, 140, 1.0,
     ["Rue de Mühlenbach", "Rue Ernest Beres", "Rue des Romains", "Rue Mameranus", "Rue Paul Wilwertz"],
     [("muhlenbach_rooms", "Cheap rooms, Mühlenbach", "cheap_residence")]),
    ("eich", "Eich", 49.6305, 6.1330, 5, 140, 1.0,
     ["Rue d'Eich", "Rue de la Station", "Rue Tony Dutreux", "Rue des Près", "Rue Lehberg"],
     [("eich_factory", "Old factory, Eich", "abandoned")]),
    ("beggen", "Beggen", 49.6445, 6.1300, 5, 140, 1.0,
     ["Rue de Beggen", "Rue Edmond Dune", "Rue des Sources", "Rue Saint-Mathieu", "Rue Jean Schaack"],
     [("beggen_rooms", "Cheap rooms, Beggen", "cheap_residence")]),
    ("dommeldange", "Dommeldange", 49.6410, 6.1440, 5, 140, 1.0,
     ["Rue de Dommeldange", "Rue Bour", "Rue Laurent Ménager", "Rue du Moulin", "Rue Jean-Pierre Lanners"],
     [("dommeldange_hotel", "Hotel kitchen, Dommeldange", "job")]),
    ("weimerskirch", "Weimerskirch", 49.6255, 6.1450, 5, 140, 1.0,
     ["Rue de Weimerskirch", "Rue Jean-Pierre Brasseur", "Rue Saint-Joseph", "Rue de Kirchberg", "Rue Neuve"],
     [("weimerskirch_rooms", "Rooms, Weimerskirch", "residence")]),
    ("pfaffenthal", "Pfaffenthal", 49.6175, 6.1335, 4, 120, 1.0,
     ["Rue Vauban", "Rue Mohrfels", "Rue Laurent Menager", "Montée de Pfaffenthal"],
     [("pfaffenthal", "Pfaffenthal (under the red bridge)", "bridge"),
      ("pfaffenthal_lift", "Pfaffenthal–Kirchberg interchange", "hub")]),
    ("kirchberg", "Kirchberg", 49.6300, 6.1650, 12, 260, 1.9,
     ["Avenue J.F. Kennedy", "Rue Alcide de Gasperi", "Place de l'Europe", "Rue Erasme", "Rue Léon Hengen",
      "Boulevard Konrad Adenauer", "Rue Charles Darwin", "Avenue John F. Kennedy", "Rue Coudenhove-Kalergi",
      "Rue Richard Coudenhove", "Boulevard Pierre Frieden", "Rue du Fort Thüngen"],
     [("kirchberg", "Kirchberg banks", "job"),
      ("kirchberg_campus", "Campus Kirchberg", "university"),
      ("eu_institutions", "EU institutions", "job"),
      ("auchan", "Auchan Kirchberg", "restaurant"),
      ("philharmonie", "Tram: Philharmonie", "hub"),
      ("kirchberg_residence", "Rooms, Kirchberg", "residence")]),
    ("grund", "Grund", 49.6080, 6.1375, 4, 120, 1.0,
     ["Rue Münster", "Bisserweg", "Rue de Trèves", "Montée du Grund"],
     [("grund", "Grund (bars)", "bar"),
      ("neumunster", "Neumünster terrace", "restaurant")]),
    ("clausen", "Clausen", 49.6130, 6.1445, 4, 120, 1.0,
     ["Rue de Clausen", "Rives de Clausen", "Montée de Clausen", "Rue Malakoff"],
     [("clausen_bars", "Rives de Clausen (bars)", "bar"),
      ("clausen_brewery", "Old brewery, Clausen", "abandoned")]),
    ("pulvermuhl", "Pulvermühl", 49.6045, 6.1490, 4, 120, 1.0,
     ["Rue de la Pulvermühl", "Rue Godchaux", "Rue de Hamm", "Rue Haute"],
     [("pulvermuhl_mill", "Abandoned mill, Pulvermühl", "abandoned")]),
    ("neudorf", "Neudorf", 49.6185, 6.1585, 5, 150, 1.2,
     ["Rue de Neudorf", "Rue du Fort Dumoulin", "Rue Sainte-Barbe", "Rue des Ardoisières", "Rue Edmond Reiffers"],
     [("neudorf_rooms", "Cheap rooms, Neudorf", "cheap_residence")]),
    ("cents", "Cents", 49.6125, 6.1685, 5, 150, 1.0,
     ["Rue de Cents", "Rue Jean-Pierre Probst", "Rue Léandre Lacroix", "Rue Tawioun", "Rue Bernard Haal"],
     [("cents_rooms", "Rooms, Cents", "residence")]),
    ("hamm", "Hamm", 49.6020, 6.1740, 5, 150, 1.0,
     ["Rue de Hamm", "Rue Haute", "Rue de Bitbourg", "Rue Pafebierg", "Rue Gustave Kahnt"],
     [("hamm_rooms", "Cheap rooms, Hamm", "cheap_residence")]),
    ("howald", "Howald", 49.5830, 6.1440, 5, 160, 1.0,
     ["Rue des Scillas", "Rue Jean Origer", "Route de Thionville", "Rue de Hesperange", "Rue Ernie Reitz"],
     [("howald_warehouses", "Howald warehouses", "job")]),
]

# Neighbourhoods connected by a bus link (closest pair of nodes).
LINKS = [
    ("ville_haute", "gare"), ("ville_haute", "grund"), ("ville_haute", "pfaffenthal"),
    ("ville_haute", "limpertsberg"), ("ville_haute", "belair"), ("ville_haute", "clausen"),
    ("gare", "bonnevoie"), ("gare", "hollerich"), ("gare", "grund"),
    ("bonnevoie", "howald"), ("bonnevoie", "pulvermuhl"), ("bonnevoie", "hamm"), ("bonnevoie", "gasperich"),
    ("hollerich", "merl"), ("hollerich", "gasperich"), ("hollerich", "cessange"),
    ("gasperich", "cloche_dor"), ("gasperich", "howald"), ("gasperich", "cessange"),
    ("cloche_dor", "cessange"), ("cloche_dor", "howald"),
    ("cessange", "merl"), ("merl", "belair"),
    ("belair", "limpertsberg"), ("belair", "rollingergrund"),
    ("limpertsberg", "rollingergrund"), ("limpertsberg", "muhlenbach"), ("limpertsberg", "pfaffenthal"),
    ("rollingergrund", "muhlenbach"),
    ("muhlenbach", "beggen"), ("muhlenbach", "eich"),
    ("eich", "pfaffenthal"), ("eich", "weimerskirch"), ("eich", "dommeldange"), ("eich", "beggen"),
    ("beggen", "dommeldange"),
    ("dommeldange", "weimerskirch"), ("dommeldange", "kirchberg"),
    ("weimerskirch", "pfaffenthal"), ("weimerskirch", "kirchberg"), ("weimerskirch", "neudorf"),
    ("pfaffenthal", "clausen"), ("pfaffenthal", "kirchberg"),
    ("clausen", "grund"), ("clausen", "neudorf"),
    ("grund", "pulvermuhl"),
    ("pulvermuhl", "hamm"), ("pulvermuhl", "cents"),
    ("neudorf", "cents"), ("neudorf", "kirchberg"),
    ("cents", "hamm"), ("cents", "kirchberg"),
]

# Express lines between specific nodes: one step each.
TRAM = [("cloche_tram", "gare"), ("gare", "hamilius"), ("hamilius", "pfaffenthal_lift"),
        ("pfaffenthal_lift", "philharmonie")]

# The train south. These places are far away in reality; on the map they sit
# below the city, with long train edges.
REGIONAL = [
    ("bettembourg", "Bettembourg (train)", "hub", 49.565, 6.125),
    ("esch", "Esch-sur-Alzette", "cheap_residence", 49.553, 6.095),
    ("belval", "Campus Belval", "university", 49.545, 6.105),
    ("thionville", "Thionville (France)", "cheap_residence", 49.553, 6.160),
]
TRAIN = [("gare", "bettembourg"), ("bettembourg", "esch"), ("esch", "belval"), ("bettembourg", "thionville")]

# Building style of each district, used by the terrain generator (ht_terrain).
STYLES = {
    "old_town": ["ville_haute", "grund", "clausen", "pfaffenthal", "pulvermuhl"],
    "urban": ["gare", "bonnevoie", "hollerich", "limpertsberg", "belair", "merl", "neudorf"],
    "towers": ["kirchberg", "cloche_dor", "gasperich"],
    "suburb": ["cessange", "rollingergrund", "muhlenbach", "eich", "beggen", "dommeldange",
               "weimerskirch", "cents", "hamm", "howald"],
    "village": ["south"],
}

# Rivers as (lat, lon) polylines. Luxembourg City sits on cliffs above them.
RIVERS = {
    "Alzette": [(49.560, 6.163), (49.575, 6.158), (49.588, 6.152), (49.598, 6.150), (49.604, 6.147),
                (49.607, 6.140), (49.6085, 6.1365), (49.611, 6.139), (49.6135, 6.1415), (49.616, 6.137),
                (49.6185, 6.1325), (49.624, 6.133), (49.630, 6.137), (49.637, 6.139), (49.645, 6.134),
                (49.656, 6.131)],
    "Pétrusse": [(49.596, 6.082), (49.600, 6.100), (49.6045, 6.112), (49.6065, 6.122), (49.607, 6.130),
                 (49.6085, 6.1365)],
}

# Forests and parks: (kind, lat, lon, radius in px).
AREAS = [
    ("forest", 49.652, 6.182, 520),   # Grünewald
    ("forest", 49.641, 6.093, 330),   # Bambesch
    ("forest", 49.568, 6.103, 330),   # Kockelscheuer
    ("forest", 49.594, 6.170, 220),   # Hamm woods
    ("park", 49.6125, 6.1255, 95),    # Parc municipal / Kinnekswiss
    ("park", 49.6040, 6.1045, 80),    # Parc de Merl
    ("park", 49.6095, 6.1240, 45),    # Pétrusse park
]

MIN_DIST = 58  # px between any two nodes
SPECIAL_DIST = 110  # px between two named places
DENSITY = 1.7  # street nodes per district = table value x DENSITY
SPREAD = 1.45  # district radius = table value x SPREAD


def main():
    rnd = random.Random(SEED)
    nodes = []
    districts = []
    by_district = {}

    def far_enough(p, special):
        # Named places carry a label, so keep them further from each other.
        return all(
            math.dist(p, n["pos"]) >= (SPECIAL_DIST if special and n["type"] != "street" else MIN_DIST)
            for n in nodes
        )

    for did, dname, lat, lon, n_streets, radius, stretch, streets, specials in DISTRICTS:
        # The table lists a base size; the board game had dense neighbourhoods.
        n_streets = round(n_streets * DENSITY)
        radius = radius * SPREAD
        stretch = min(stretch, 1.5)
        centre = to_px(lat, lon)
        districts.append({"id": did, "name": dname, "pos": centre})
        members = []
        entries = [(sid, sname, stype) for sid, sname, stype in specials]
        entries += [(f"{did}_{i + 1}", streets[i % len(streets)], "street") for i in range(n_streets)]
        for k, (nid, name, ntype) in enumerate(entries):
            for attempt in range(4000):
                # Specials near the centre, streets spread around.
                special = ntype != "street"
                r = radius * (0.15 + 0.85 * math.sqrt(rnd.random())) if not special else radius * (0.15 + 0.6 * math.sqrt(rnd.random()))
                if attempt > 2000:
                    r *= 1.4
                a = rnd.random() * math.tau
                p = [round(centre[0] + math.cos(a) * r * stretch), round(centre[1] + math.sin(a) * r)]
                if far_enough(p, special):
                    break
            node = {"id": nid, "name": name, "type": ntype, "pos": p, "district": did}
            nodes.append(node)
            members.append(node)
        by_district[did] = members

    regional = []
    for nid, name, ntype, lat, lon in REGIONAL:
        p = to_px(lat, lon)
        # Squash the real distance so the south fits under the city.
        p[1] = round(3700 + (p[1] - to_px(49.565, 6.125)[1]) * 0.5)
        node = {"id": nid, "name": name, "type": ntype, "pos": p, "district": "south"}
        nodes.append(node)
        regional.append(node)
    districts.append({"id": "south", "name": "The South (by train)", "pos": [to_px(49.565, 6.125)[0], 3640]})
    for d in districts:
        d["style"] = next(style for style, ids in STYLES.items() if d["id"] in ids)
    rivers = [{"name": name, "points": [to_px(lat, lon) for lat, lon in pts]} for name, pts in RIVERS.items()]
    areas = [{"kind": kind, "pos": to_px(lat, lon), "radius": r} for kind, lat, lon, r in AREAS]

    edges = {}

    def add(a, b, kind):
        key = tuple(sorted((a, b)))
        if key[0] != key[1] and key not in edges:
            edges[key] = kind

    # Inside a district: minimum spanning tree + each node's nearest neighbour,
    # which gives connected little street networks with a few loops.
    for members in by_district.values():
        ids = [m["id"] for m in members]
        pos = {m["id"]: m["pos"] for m in members}
        in_tree = {ids[0]}
        while len(in_tree) < len(ids):
            best = min(((a, b) for a in in_tree for b in ids if b not in in_tree),
                       key=lambda e: math.dist(pos[e[0]], pos[e[1]]))
            add(best[0], best[1], "walk")
            in_tree.add(best[1])
        for a in ids:
            near = sorted((b for b in ids if b != a), key=lambda b: math.dist(pos[a], pos[b]))
            for b in near[:2]:
                if math.dist(pos[a], pos[b]) < 2.2 * MIN_DIST * 2:
                    add(a, b, "walk")

    # Between districts: a bus link between the closest street nodes.
    for da, db in LINKS:
        a, b = min(((x, y) for x in by_district[da] for y in by_district[db]),
                   key=lambda e: math.dist(e[0]["pos"], e[1]["pos"]) + (0 if e[0]["type"] == e[1]["type"] == "street" else 40))
        add(a["id"], b["id"], "bus")
    for a, b in TRAM:
        add(a, b, "tram")
    for a, b in TRAIN:
        add(a, b, "train")

    ids = {n["id"] for n in nodes}
    assert len(ids) == len(nodes), "duplicate node ids"
    for (a, b) in edges:
        assert a in ids and b in ids, (a, b)

    # Shift everything so the top-left node sits at (100, 100).
    min_x = min(n["pos"][0] for n in nodes) - 100
    min_y = min(n["pos"][1] for n in nodes) - 100
    for item in nodes + districts + areas:
        item["pos"] = [item["pos"][0] - min_x, item["pos"][1] - min_y]
    for river in rivers:
        river["points"] = [[x - min_x, y - min_y] for x, y in river["points"]]

    city = {
        "id": "luxembourg",
        "name": "Luxembourg City",
        "districts": districts,
        "rivers": rivers,
        "areas": areas,
        "nodes": nodes,
        "edges": [[a, b, kind] for (a, b), kind in sorted(edges.items())],
    }
    OUT.parent.mkdir(parents=True, exist_ok=True)
    OUT.write_text(json.dumps(city, indent=1, ensure_ascii=False) + "\n")
    w = max(n["pos"][0] for n in nodes) + 100
    h = max(n["pos"][1] for n in nodes) + 100
    print(f"{OUT}: {len(nodes)} nodes, {len(edges)} edges, {len(districts)} districts, {w}x{h}px")


if __name__ == "__main__":
    main()
