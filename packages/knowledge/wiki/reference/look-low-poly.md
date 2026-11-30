<!-- Generated from the built-in catalogue owners by og api gen. -->

<a id="look-low-poly"></a>
### `low-poly`

Simple chunky models, visible planar facets and clean toy-bright material colours; soft contact shadows anchor every piece without blurring the playfield.

```json
{
  "artBible": {
    "avoid": [
      "smooth high-poly forms that hide facets",
      "photographic textures",
      "tilt-shift blur across the playfield",
      "paper grain or folded-card construction"
    ],
    "direction": "Combine economical planar silhouettes with the tactile clarity of toy pieces: broad facets, tiny edge highlights, bright local colour and soft contact shadows. Keep every playable surface sharp."
  },
  "assets": {
    "faceBudget": "props 50 to 500 triangles, characters 300 to 1500",
    "logicalResolution": "native output",
    "outlinePx": "0",
    "spriteScale": "chunky figures 1 to 2 m",
    "textureDensity": "flat colour or one palette texture"
  },
  "category": "low-poly",
  "checks": [
    "Broad flat-shaded facets remain visible on round forms and silhouettes are readable at play distance.",
    "Each piece carries clean local colour rather than detailed photographic texture; small bevels catch the light without smoothing away the facets.",
    "Soft contact shadows ground the pieces, while distant layers lose contrast and the whole playfield stays sharp."
  ],
  "descriptor": "Simple chunky models, visible planar facets and clean toy-bright material colours; soft contact shadows anchor every piece without blurring the playfield.",
  "intended": "Hard edges between broad planes, simplified chunky proportions and clean material colour are the style, not missing normals, missing detail or missing textures.",
  "look": {
    "layers": [
      "frame",
      "conform"
    ],
    "missing": [],
    "mood": "bright",
    "preset": "templates/looks/low-poly.ts",
    "presetReady": true,
    "primitives": [
      "StandardMaterialDesc.flatShading",
      "MaterialStyle.surface",
      "ArtShape.bevel",
      "PostEffects.ao",
      "Fog",
      "Sky"
    ],
    "profiles": [
      "3d"
    ],
    "support": "full",
    "views": [
      "isometric-2.5d",
      "third-person-3d",
      "first-person-3d"
    ]
  },
  "name": "Low-poly",
  "palette": {
    "rules": "One clean colour per material; saturated accents and warm light, cooler quieter distance.",
    "size": "16 to 32 colours"
  },
  "premise": {
    "audience": "all ages",
    "era": "contemporary",
    "genre": "exploration, platformer, puzzle, builder, racing",
    "mood": "playful, airy, cheerful"
  },
  "preview": "previews/low-poly.webp",
  "slug": "low-poly",
  "ui": "candy",
  "uiSeeds": {
    "neutral": "#8a8577",
    "primary": "#2f9c8a"
  }
}
```
