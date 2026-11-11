# Reviewed gameplay locations

These bindings use the cached features in `luxembourg.json`, whose provenance and
checksum are in `sources.json`. Normal builds never perform geocoding or fetch a
replacement feature by name. The map inspector distinguishes the following:

| Placement | What the pin means |
|---|---|
| Site | Identified venue/site reference; not a surveyed entrance. |
| Access | Named access/transport point serving the destination. |
| Area reference | A representative mapped feature in the named area; not individual premises. |

Each entry in `game_anchors.json` records the expected source name and type, a
review note and references. The build rejects missing or ambiguous source IDs,
identity/type changes, coordinates outside the registered crop, and unknown game
stop IDs. A source update therefore requires an explicit review of changed
bindings. Geographic identity is not evidence that the real venue offers the
fictional actions or prices in the game.

## This batch

| Gameplay stop | Cached OSM reference | Placement | Review basis |
|---|---|---|---|
| Cloche d’Or shopping centre | `area/645974313` · Cloche d’Or Shopping Center (mall) | Site | Exact named mall footprint reference. |
| Tram: Stadion (Cloche d’Or) | `node/11688067545` · Stadion (transport) | Access | Named tram platform serving the stadium/Cloche d’Or area. |
| Glacis | `node/8841437139` · Glacismaart (marketplace) | Area reference | Named market on the Champ du Glacis; not an individual bar. |
| Place de Paris | `node/7254966113` · Paräisser Plaz / Place de Paris (transport) | Area reference | Named tram stop in the square; not an assertion about a specific restaurant. |
| Pfaffenthal–Kirchberg interchange | `node/4268823777` · Gare Pfaffenthal-Kirchberg (transport) | Access | Railway/funicular interchange reference; not the panoramic lift. |
| Campus Limpertsberg | `node/617142704` · Uni Campus Limpertsberg (transport) | Access | Explicitly named campus bus stop; no university-building entrance is inferred. |

The existing six bindings are retained, with their reference types made explicit:
Gare and Auchan are site references; Hamilius and Philharmonie are transport access
points; Rotondes is a cultural-venue site; Neumünster is an abbey/terrace area
reference. Source types remain visible in the registry rather than being rewritten
to match fictional gameplay categories.

The importer stores area references as `area/<original ID>` without retaining
whether the source was a way or relation. Their references point into the cached
dataset; we do not fabricate a canonical OSM way/relation URL for those IDs.

## External checks

- [Luxtram: opening of the Stadion extension](https://www.luxtram.lu/fr/le-tram-arrive-au-stade-marche-a-blanc-a-partir-du-lundi-24-juin-2024/)
  confirms the station name. [Stade de Luxembourg access information](https://www.stadedeluxembourg.lu/en/practical-information/getting-here)
  identifies the tram stop serving the stadium.
- [Ville de Luxembourg: Glacismaart](https://www.vdl.lu/fr/visiter/loisirs-et-divertissement/marches-et-brocantes/glacismaart)
  locates the market on the Champ du Glacis.
- [CFL: Pfaffenthal–Kirchberg station](https://www.cfl.lu/fr-fr/network/station/gare-de-pfaffenthal-kirchberg)
  and [Transports.lu: funicular](https://transports.public.lu/fr/se-deplacer/transports-publics/funiculaire.html)
  identify the interchange. [City elevator information](https://www.vdl.lu/en/getting-around/bike-or-foot/elevators)
  documents the separate Pfaffenthal–Ville Haute panoramic lift.
- The [University of Luxembourg handbook](https://www.uni.lu/wp-content/uploads/sites/3/2023/12/Handbook_2023_UNI_LU_compressed-2.pdf)
  identifies Campus Limpertsberg at 162a, avenue de la Faïencerie. The cached
  `Uni Campus Limpertsberg` bus stop is used explicitly as access, not as a campus
  building polygon.

## Still approximate

Most local street stops, generic employment/dining areas, fictional residences,
Campus Kirchberg (not matched to an unrelated university feature), and the southern
satellite towns remain unverified. Their curated game positions are preserved.
Travel links remain abstract stop connections; this batch does not introduce real
walking itineraries, service timetables, or change graph costs.
