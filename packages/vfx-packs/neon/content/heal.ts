import { file } from '@origingame/engine/author';
// Recovery Aura: On the ground under a healed actor.
export default file.vfx2d({
  "recipe": {
    "name": "Recovery Aura",
    "w": 112,
    "h": 144,
    "frames": 16,
    "fps": 15,
    "loop": false,
    "seed": 113,
    "ramps": {
      "main": [
        "#008844",
        "#28ff78",
        "#b4ffd0",
        "#ffffff"
      ],
      "spark": [
        "#0088ff",
        "#36f1ff",
        "#e0ffff"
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
        "y": 1.05,
        "glow": 1.4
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
        "size": 5,
        "glow": 1.4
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
        "shape": "diamond",
        "size": 4,
        "twinkle": 2,
        "glow": 1.4
      }
    ],
    "pivot": [
      0.5,
      0.88
    ],
    "supersample": 4,
    "cleanup": false,
    "outline": "none"
  }
});
