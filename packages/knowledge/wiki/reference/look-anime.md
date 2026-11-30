<!-- Generated from the built-in catalogue owners by og api gen. -->

<a id="look-anime"></a>
### `anime`

Expressive drawn characters and clean cel bands with cool violet shadows, delicate dark contours and luminous skies; side-view illustration in 2D and cel-shaded volumes in 3D.

```json
{
  "artBible": {
    "avoid": [
      "photographic skin",
      "gritty ink hatching",
      "heavy black rims",
      "blown-out faces"
    ],
    "direction": "Precise animation drawing and expressive silhouettes, cool-tinted cel shadows, restrained fine contours and layered luminous scenery. Draw side-view sprites as illustration; build 3D characters for clean shadow bands."
  },
  "assets": {
    "faceBudget": "3D props and characters 15000 to 40000 triangles",
    "logicalResolution": "native output",
    "outlinePx": "2.5, thinning with distance in 3D",
    "spriteScale": "2D characters 192 to 320 px",
    "textureDensity": "flat or lightly painted, up to 2048 texels"
  },
  "category": "anime",
  "checks": [
    "Characters have clean silhouettes, expressive faces and two decisive shadow tones rather than photographic gradients.",
    "Cool violet shadows preserve the local colour, and fine dark contours thin with distance in 3D.",
    "The characters stay crisp and more contrasted than the layered atmospheric background; bright accents never erase faces or line work."
  ],
  "descriptor": "Expressive drawn characters and clean cel bands with cool violet shadows, delicate dark contours and luminous skies; side-view illustration in 2D and cel-shaded volumes in 3D.",
  "intended": "Hard shadow bands, cool-tinted shade and fine drawn contours are the style, not lighting discontinuities, colour casts or outline artefacts.",
  "look": {
    "authored": [
      {
        "kind": "character",
        "what": "an expressive side-view animation drawing, precise fine contour, two cel tones, cool violet shade and a clear pose; for 3D use smooth volumes designed for clean cel bands"
      },
      {
        "kind": "backdrop",
        "what": "a side-view painted animation background with luminous sky and quiet layered distance, clear staging behind the character"
      }
    ],
    "layers": [
      "frame",
      "conform",
      "authored"
    ],
    "missing": [
      "2D characters and backgrounds are authored illustration, not a post-process"
    ],
    "mood": "bright",
    "preset": "templates/looks/anime.ts",
    "presetReady": true,
    "primitives": [
      "StandardMaterialDesc.toon",
      "MaterialStyle.shadowTint",
      "MaterialStyle.outlineWidth",
      "ArtPalette.rampSteps",
      "ArtLine.width"
    ],
    "profiles": [
      "2d",
      "3d"
    ],
    "support": "content",
    "views": [
      "side-2d",
      "isometric-2.5d",
      "third-person-3d",
      "first-person-3d"
    ]
  },
  "name": "Anime",
  "palette": {
    "rules": "Two decisive tones per material, cool indigo shadows, warm light and restrained luminous accents.",
    "size": "24 to 48 colours"
  },
  "premise": {
    "audience": "general and animation fans",
    "era": "contemporary animation",
    "genre": "adventure, RPG, action, visual novel",
    "mood": "expressive, hopeful, dramatic"
  },
  "preview": "previews/anime.webp",
  "slug": "anime",
  "ui": "anime",
  "uiSeeds": {
    "neutral": "#2a3060",
    "primary": "#4f5bd5"
  }
}
```
