import { file } from '@origingame/engine/author';
// Arcane Burst: At a spell cast or impact.
export default file.vfx2d({
  "recipe": {
    "name": "Arcane Burst",
    "w": 48,
    "h": 48,
    "frames": 14,
    "fps": 16,
    "loop": false,
    "seed": 109,
    "ramps": {
      "main": [
        "#3c1c58",
        "#8c3cb8",
        "#e88cf4",
        "#ffffff"
      ],
      "alt": [
        "#2a4c98",
        "#5cbcf8",
        "#e4faff"
      ],
      "spark": [
        "#c47c28",
        "#fcd84c",
        "#ffffff"
      ]
    },
    "layers": [
      {
        "type": "glyph",
        "ramp": "$main",
        "r": 0.72,
        "rings": [
          1.0,
          0.72
        ],
        "star": 6,
        "step": 2,
        "spin": 1.0,
        "draw": 0.25,
        "t1": 0.75
      },
      {
        "type": "ring",
        "ramp": "$alt",
        "r0": 0.18,
        "r1": 0.92,
        "th": 0.1,
        "breakup": 0.35,
        "t1": 0.7
      },
      {
        "type": "particles",
        "ramp": "$spark",
        "mode": "burst",
        "count": 10,
        "speed": [
          1.2,
          2.1
        ],
        "drag": 2.4,
        "life": [
          0.35,
          0.7
        ],
        "shape": "square",
        "size": 2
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
