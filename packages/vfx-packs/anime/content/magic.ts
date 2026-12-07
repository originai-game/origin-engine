import { file } from '@origingame/engine/author';
// Arcane Burst: At a spell cast or impact.
export default file.vfx2d({
  "recipe": {
    "name": "Arcane Burst",
    "w": 128,
    "h": 128,
    "frames": 14,
    "fps": 16,
    "loop": false,
    "seed": 109,
    "ramps": {
      "main": [
        "#2b2478",
        "#6d52f2",
        "#c8b4ff",
        "#ffffff"
      ],
      "alt": [
        "#1e3ec0",
        "#48b8ff",
        "#e8fbff"
      ],
      "spark": [
        "#ff7a2a",
        "#ffe054",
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
        "t1": 0.75,
        "glow": 0.5
      },
      {
        "type": "ring",
        "ramp": "$alt",
        "r0": 0.18,
        "r1": 0.92,
        "th": 0.1,
        "breakup": 0.35,
        "t1": 0.7,
        "glow": 0.5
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
        "shape": "star",
        "size": 5,
        "glow": 0.5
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
