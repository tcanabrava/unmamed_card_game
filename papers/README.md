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

Downloaded references belong here; acquisition metadata and measurements belong
in `../real_maps/`. The paper retains its authors' copyright and arXiv license.
