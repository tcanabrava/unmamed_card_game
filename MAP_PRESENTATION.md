# City and battle presentation

The game commits movement once in the rules. `TravelMotion` presents the cached
walking/transit geometry as a series of short hops; the camera, player label,
fog reveal and minimap follow the visible piece. Actions and arrival dialogs wait
until it lands. Loading a save or changing chapters places the piece immediately.

The student, enemies, police and politician stand on the map as die-cut standees
of their battle artwork, drawn in their painted colours day and night. They
breathe in two steps, waddle while walking and face the way they walk. Characters
without a picture keep the plain pawn. Places are pixel-art badges, one colour and
icon per kind; unexplored ones show a question mark. After a movement roll the
stops in reach carry a ring and the others turn grey. The travel button names its
movement cost, or why the stop cannot be reached yet. The chosen route is a ribbon whose
chevrons march to the destination; the pawn rolls it up while walking, and it
stays hidden over unexplored ground. F8 (reduced motion) stops the standees,
arrow, chevrons and unrolling.

Route clearance eases each building's vertex alpha between 1 and 0.18. Buildings
move between opaque and blended mesh batches only at transition boundaries;
positions, baked roof/wall normals and RGB stay unchanged. Blended buildings do
not cast opaque shadows.

`BattlePlugin` covers the city with a retained illustrated stage during encounters
and the final exam. Enemy IDs select their portrait and one of six locations.
The HUD, card hand, dice and encounter controls retain their existing mechanics.
Selecting cards does not rebuild the stage. Backgrounds crop to fill the arena;
character images keep their aspect ratio. Map interaction is suspended in battle.

Battle art is in `assets/battle/`; `prompts.json` records the exact generation
prompts. Names and rules stay in Fluent/data rather than being painted into art.

Water uses the source map's polygon rings, including holes, rather than a convex
hull or raster outline. Triangulation and terrain fitting happen in the Cargo
build script. Synthetic maps use vector ribbons along their river centerlines.
Baked city format HTCITY09 stores tree locations and variation seeds alongside indexed road batches, water geometry, the minimap mask, and the per-texel ground `Surface` layer. The map view builds seasonal foliage from those seeds, keeping tree locations consistent throughout the year. The loader also accepts HTCITY07 and HTCITY08.
The ground texture underneath uses bank colors to remove blue stair-step fringes.
The water material uses analytic moving ripples, perturbed surface normals and
PBR lighting. It is a visual surface effect, not a fluid simulation. Bridges use
normal depth testing. Terrain and building palettes gain chroma in sRGB before
building colors are converted to linear lighting values; neutral roads stay gray.

Validation: headless tests cover route orientation, hop landing, reversible alpha
transitions, preserved building normals, water islands/area and water normals,
and complete enemy artwork coverage. GPU screenshots additionally check shader
compilation and battle composition. These checks do not replace a human playtest.
