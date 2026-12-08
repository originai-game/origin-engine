# settlement-slope

A village on rolling noise ground: the terrain's roads stage picks one
site from the relief and routes roads to two given places, the plots
stage lays lots along them, and `content/buildings/village.ts` fills the
lots. `content/scatter/roads.ts` sweeps the roads' asphalt carriageway
and gravel verges and lines them with lamps; the materials stage,
listed last, paints grass and rock on the steep (the roads' fresh cuts
included), and the roads' and plots' layer lies over it.

The terrain textures are pinned in `og-assets.json`
(`bun scripts/assets.ts ensure`); the road textures use angular stones as tilted Voronoi facets (LICENSES.md).
