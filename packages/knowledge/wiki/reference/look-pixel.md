<!-- Generated from the built-in catalogue owners by og api gen. -->

<a id="look-pixel"></a>
### `pixel`

Crisp sprites and tiles with stepped colour ramps on a strict pixel grid, drawn from the side with parallax or from above with upright y-sorted figures and readable paths.

```json
{
  "artBible": {
    "avoid": [
      "antialiased or mixed-resolution sprites",
      "blur",
      "decoration hiding walkable paths"
    ],
    "direction": "A single strict grid in both views: stepped volume, strong playable silhouettes, layered side-view parallax or overhead paths with upright characters sorted by their feet. The view is a camera and drawing choice, not a variant."
  },
  "assets": {
    "faceBudget": "none (2D)",
    "logicalResolution": "480 x 270",
    "outlinePx": "1 dark logical pixel, selectively broken by light",
    "spriteScale": "16 x 16 tiles, 24 to 48 px characters",
    "textureDensity": "1 texel per logical pixel"
  },
  "category": "pixel",
  "checks": [
    "Sprite shading steps through four to six tones per material and edges stay on one logical pixel grid.",
    "In side view the background layers separate from the playfield; from above, floor, cliff faces and paths read before decoration.",
    "Tile seams have no gaps or bleeding and top-down figures overlap by their feet, with no mixed-resolution edges."
  ],
  "descriptor": "Crisp sprites and tiles with stepped colour ramps on a strict pixel grid, drawn from the side with parallax or from above with upright y-sorted figures and readable paths.",
  "intended": "Hard single-cell steps, repeating tiles, stepped colour ramps and upright figures on an overhead map are the style, not aliasing, tiling errors or perspective mistakes.",
  "look": {
    "layers": [
      "frame",
      "conform",
      "runtime"
    ],
    "missing": [],
    "mood": "bright",
    "preset": "templates/looks/pixel.ts",
    "presetReady": true,
    "primitives": [
      "Stylise.pixelHeight",
      "Stylise.pixelSnap",
      "Antialias off",
      "sprite layers for parallax"
    ],
    "profiles": [
      "2d"
    ],
    "support": "full",
    "views": [
      "side-2d",
      "top-down-2d"
    ]
  },
  "name": "Pixel",
  "palette": {
    "rules": "Four to six tone ramps; cool shadows and warm highlights; characters saturated, paths and floors quieter.",
    "size": "32 to 64 colours"
  },
  "premise": {
    "audience": "general and nostalgic players",
    "era": "early 1990s consoles",
    "genre": "platformer, action RPG, tactics, farming, overhead adventure",
    "mood": "energetic, adventurous, cosy"
  },
  "preview": "previews/pixel.webp",
  "slug": "pixel",
  "ui": "pixel",
  "uiSeeds": {
    "accent": "#ffcd75",
    "neutral": "#333c57",
    "primary": "#3b5dc9"
  }
}
```
