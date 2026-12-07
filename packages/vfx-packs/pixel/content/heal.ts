import { file } from '@origingame/engine/author';
// Recovery Aura: On the ground under a healed actor.
export default file.vfx2d({
  "recipe": {
    "name": "Recovery Aura",
    "w": 40,
    "h": 56,
    "frames": 16,
    "fps": 15,
    "loop": false,
    "seed": 113,
    "ramps": {
      "main": [
        "#1e5c38",
        "#48b858",
        "#b4f88c",
        "#f4fff0"
      ],
      "spark": [
        "#6c9cc0",
        "#b4e8fc",
        "#ffffff"
      ]
    },
    "layers": [
      {
        "type": "ring",
        "ramp": "$main",
        "r0": 0.28,
        "r1": 0.92,
        "th": 0.12,
        "squash": 0.32,
        "breakup": 0.25,
        "y": 1.05
      },
      {
        "type": "particles",
        "ramp": "$main",
        "mode": "rise",
        "count": 8,
        "y": 0.95,
        "area": 0.6,
        "areaY": 0.25,
        "speed": [
          0.8,
          1.4
        ],
        "life": [
          0.48,
          0.85
        ],
        "emit": 0.45,
        "shape": "plus",
        "size": 2
      },
      {
        "type": "particles",
        "ramp": "$spark",
        "mode": "rise",
        "count": 6,
        "y": 0.95,
        "area": 0.65,
        "speed": [
          0.5,
          1.0
        ],
        "life": [
          0.4,
          0.78
        ],
        "emit": 0.55,
        "shape": "square",
        "size": 2,
        "twinkle": 2
      }
    ],
    "pivot": [
      0.5,
      0.88
    ],
    "supersample": 1,
    "cleanup": true,
    "outline": "outside",
    "outlineColor": "$lookOutline",
    "line": 1,
    "dither": 0.35
  }
});
