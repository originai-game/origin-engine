import { file } from '@origingame/engine/author';
// Barrier Field: Loops around a guarded actor.
export default file.vfx2d({
  "recipe": {
    "name": "Barrier Field",
    "w": 128,
    "h": 128,
    "frames": 14,
    "fps": 14,
    "loop": true,
    "seed": 112,
    "ramps": {
      "main": [
        "#2844a8",
        "#58b0ff",
        "#e0f6ff"
      ]
    },
    "layers": [
      {
        "type": "bubble",
        "ramp": "$main",
        "r": 0.82,
        "th": 0.034,
        "hex": 0,
        "fill": 0,
        "shimmer": 1,
        "glow": 0.5
      },
      {
        "type": "glyph",
        "ramp": "$main",
        "rings": [1, 0.9],
        "r": 0.74,
        "star": 0,
        "ticks": 16,
        "runes": 6,
        "spin": -1,
        "glow": 0.4
      }
    ],
    "supersample": 4,
    "cleanup": false,
    "outline": "outside",
    "outlineColor": "$lookOutline",
    "line": 2,
    "innerLine": 1
  }
});
