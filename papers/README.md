# Scientific references

- **CityGen: Infinite and Controllable City Layout Generation**, Jie Deng et al.,
  arXiv:2312.01508v2 (11 April 2025).
  [Paper](https://arxiv.org/html/2312.01508v2) ·
  [Local PDF](CityGen-2312.01508v2.pdf).

We use its separation of semantic layout and height fields as an architectural
reference. The original procedural generator and the current GIS build pipeline
do not implement or ship CityGen's trained diffusion models. Real OSM building
polygons preserve their original concavities and holes; convex hull reconstruction
is only needed for the older raster-generated buildings.

## City lighting

- **NightLighting: a nocturnal urban illumination approach**, I. Muñoz-Pandiella,
  C. Andújar, and G. Patow (Eurographics UDMV, 2013). Sections 3.1–3.2 describe
  adding the contributions of overlapping lamps into a ground lightmap and
  sampling that map on façades with height attenuation. Section 3.3 describes
  the separate close-view photon mapping technique.
  [Local PDF](NightLighting-2013.pdf) · [Publisher](https://doi.org/10.2312/UDMV/UDMV13/013-016).
- **Rendering Night Cities**, Tereza Hlavová (CESCG, 2025). Section 4.5 documents
  extracting real fixture locations from OpenStreetMap and obtaining elevations
  separately. Sections 5–6 report ray-tracing tests and limitations.
  [Local PDF](Rendering-Night-Cities-2025.pdf) · [Publisher](https://cescg.org/cescg_submission/rendering-night-cities/).
- **Procedural Window Lighting Effects for Real-Time City Rendering**, Jennifer
  Chandler, Lei Yang, and Liu Ren (ACM I3D, 2015). Section 3 uses façade UVs and
  an existing window cutout mask to vary which rooms are lit, along with their
  colors and brightness.
  [Local PDF](Procedural-Window-Lighting-2015.pdf) · [Author PDF](https://leiy.cc/publications/procwin/procwin.pdf).

Downloaded references belong here; acquisition metadata and measurements belong
in `../real_maps/`. Each paper retains its original copyright and terms.
