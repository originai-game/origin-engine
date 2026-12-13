import { file } from '@origingame/engine/author';
// Barrier Field: Loops around a guarded actor.
export default file.vfx2d({
  "recipe": {
    "name": "Barrier Field",
    "w": 48,
    "h": 48,
    "frames": 14,
    "fps": 14,
    "loop": true,
    "seed": 112,
    "ramps": {
      "main": [
        "#245088",
        "#48a4e0",
        "#c4f0ff"
      ]
    },
    "layers": [
      {
        "type": "bubble",
        "ramp": "$main",
        "r": 0.82,
        "th": 0.045,
        "hex": 0,
        "fill": 0,
        "shimmer": 1
      },
      {
        "type": "particles",
        "ramp": "$main",
        "mode": "orbit",
        "count": 9,
        "orbitR": 0.72,
        "life": [0.36, 0.68],
        "shape": "diamond",
        "size": [2, 1],
        "twinkle": 1
      }
    ],
    "supersample": 1,
    "cleanup": true,
    "outline": "outside",
    "outlineColor": "$lookOutline",
    "line": 1,
    "dither": 0.35
  }
});
