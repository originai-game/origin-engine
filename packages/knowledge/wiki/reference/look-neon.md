<!-- Generated from the built-in catalogue owners by og api gen. -->

<a id="look-neon"></a>
### `neon`

Luminous vector lines, grids and bright particles on dark fields; colour-coded silhouettes and restrained halos keep every shape legible.

```json
{
  "artBible": {
    "avoid": [
      "filled shaded surfaces",
      "grey backgrounds",
      "too many hues",
      "halos hiding the silhouette"
    ],
    "direction": "Luminous lines on black, grids for space, controlled particle accents and bloom that never obscures the line work."
  },
  "assets": {
    "faceBudget": "line geometry",
    "logicalResolution": "native output",
    "outlinePx": "the line is the shape",
    "spriteScale": "line widths 1 to 3 px",
    "textureDensity": "none (emissive colour)"
  },
  "category": "neon",
  "checks": [
    "Thin bright contours and grids describe the playable shapes against a near-black field without losing their silhouettes.",
    "A halo surrounds each bright line but leaves nearby lines and coloured parts distinguishable.",
    "The geometry reads as luminous line work rather than filled shaded surfaces; distinct hues communicate player, hazard and reward."
  ],
  "descriptor": "Luminous vector lines, grids and bright particles on dark fields; colour-coded silhouettes and restrained halos keep every shape legible.",
  "intended": "Near-black fields, bright thin lines, luminous halos and unfilled geometry are the style, not underexposure, missing surfaces or an absent backdrop.",
  "look": {
    "authored": [
      {
        "kind": "prop",
        "what": "line art: black interiors, one saturated emissive hue per part and clean readable contours"
      },
      {
        "kind": "character",
        "what": "a recognisable luminous silhouette with black interior, one outline hue and one accent, no shaded textures"
      }
    ],
    "layers": [
      "frame",
      "conform",
      "authored"
    ],
    "missing": [
      "line art is authored content: 2D luminous contours or 3D near-black faces with saturated emissive edges"
    ],
    "mood": "dark",
    "preset": "templates/looks/neon.ts",
    "presetReady": true,
    "primitives": [
      "RenderSettings.bloom",
      "emissive unlit materials",
      "Trail",
      "Beam",
      "particles",
      "PostEffects.chromaticAberration"
    ],
    "profiles": [
      "2d",
      "3d"
    ],
    "support": "content",
    "views": [
      "side-2d",
      "top-down-2d",
      "third-person-3d"
    ]
  },
  "name": "Neon",
  "palette": {
    "rules": "One meaning per hue; white only at the hottest tiny centres.",
    "size": "black plus 2 to 4 saturated hues"
  },
  "premise": {
    "audience": "arcade and rhythm players",
    "era": "vector arcade and contemporary neon",
    "genre": "arcade shooter, rhythm, racing",
    "mood": "electric, hypnotic, intense"
  },
  "preview": "previews/neon.webp",
  "slug": "neon",
  "ui": "neon"
}
```
