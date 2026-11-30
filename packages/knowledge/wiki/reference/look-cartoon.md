<!-- Generated from the built-in catalogue owners by og api gen. -->

<a id="look-cartoon"></a>
### `cartoon`

Clean exaggerated shapes with warm dark contours and two or three flat tones per material: illustrated sprites in 2D, cel-shaded outlined models in 3D.

```json
{
  "artBible": {
    "avoid": [
      "photographic lighting",
      "airbrushed gradients",
      "dense hatching",
      "gritty surface marks"
    ],
    "direction": "One cartoon language across drawings and volumes: clean flat fills, warm contours, expressive exaggerated silhouettes and readable staging. Retain the comic's strong crease accents, not its gritty hatching or print noise."
  },
  "assets": {
    "faceBudget": "3D props and characters under 30000 triangles",
    "logicalResolution": "native output",
    "outlinePx": "2 warm dark",
    "spriteScale": "2D characters 96 to 160 px",
    "textureDensity": "2D illustrations at 1x; 3D flat-colour or lightly drawn textures"
  },
  "category": "cartoon",
  "checks": [
    "Each material reads as two or three broad tones, without photographic texture or airbrushed gradients.",
    "Figures and props keep a clean warm dark contour; in 3D the line follows silhouettes and major creases without covering the fills.",
    "Exaggerated silhouettes and saturated characters read immediately against quieter layered backgrounds."
  ],
  "descriptor": "Clean exaggerated shapes with warm dark contours and two or three flat tones per material: illustrated sprites in 2D, cel-shaded outlined models in 3D.",
  "intended": "Flat stepped fills, warm dark contours and simple exaggerated proportions are the style, not banding, halos or missing surface detail.",
  "look": {
    "authored": [
      {
        "kind": "character",
        "what": "in 2D, a clean cartoon drawing with exaggerated shapes, two or three flat tones and a warm dark contour; in 3D, an expressive model with broad clean cel-shaded forms"
      },
      {
        "kind": "backdrop",
        "what": "simple layered colour planes, lighter and less contrasted than the characters, composed for the selected side or top-down view"
      }
    ],
    "layers": [
      "frame",
      "conform",
      "authored"
    ],
    "missing": [
      "2D illustration is authored content; conformance cannot invent characters or backdrops"
    ],
    "mood": "bright",
    "preset": "templates/looks/cartoon.ts",
    "presetReady": true,
    "primitives": [
      "StandardMaterialDesc.toon",
      "MaterialStyle.outlineWidth",
      "Stylise.posterize",
      "Stylise.posterizeMode",
      "ArtLine.width",
      "ArtPalette.rampSteps"
    ],
    "profiles": [
      "2d",
      "3d"
    ],
    "support": "content",
    "views": [
      "side-2d",
      "top-down-2d",
      "isometric-2.5d",
      "third-person-3d",
      "first-person-3d"
    ]
  },
  "name": "Cartoon",
  "palette": {
    "rules": "Three tones per material; saturated characters, softer backgrounds; contours dark warm brown.",
    "size": "16 to 32 colours"
  },
  "premise": {
    "audience": "all ages and families",
    "era": "contemporary illustration",
    "genre": "platformer, adventure, brawler, puzzle, casual",
    "mood": "cheerful, expressive, whimsical"
  },
  "preview": "previews/cartoon.webp",
  "slug": "cartoon",
  "ui": "cartoon"
}
```
