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
        "#6e00ff",
        "#d420ff",
        "#ff8aff",
        "#ffffff"
      ],
      "alt": [
        "#0078ff",
        "#36f1ff",
        "#ffffff"
      ],
      "spark": [
        "#00a8ff",
        "#36f1ff",
        "#e8ffff"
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
        "glow": 1.4
      },
      {
        "type": "ring",
        "ramp": "$alt",
        "r0": 0.18,
        "r1": 0.92,
        "th": 0.1,
        "breakup": 0.35,
        "t1": 0.7,
        "glow": 1.4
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
        "shape": "diamond",
        "size": 5,
        "glow": 1.4
      }
    ],
    "supersample": 4,
    "cleanup": false,
    "outline": "none"
  }
});
