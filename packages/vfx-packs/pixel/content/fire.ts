import { file } from '@origingame/engine/author';
// Flame Loop: Loops at a brazier or torch base.
export default file.vfx2d({
  "recipe": {
    "name": "Flame Loop",
    "w": 40,
    "h": 48,
    "frames": 14,
    "fps": 14,
    "loop": true,
    "seed": 105,
    "ramps": {
      "main": [
        "#6c1c2c",
        "#d84828",
        "#f89c34",
        "#fff4b8"
      ],
      "spark": [
        "#c47c28",
        "#fcd84c",
        "#ffffff"
      ]
    },
    "layers": [
      {
        "type": "flame",
        "ramp": "$main",
        "w": 0.74,
        "hgt": 1.65,
        "taper": 0.46,
        "freq": 2,
        "rough": 0.34,
        "speed": 1.2,
        "flick": 0.28,
        "y": 0.82
      },
      {
        "type": "particles",
        "ramp": "$spark",
        "mode": "rise",
        "count": 6,
        "y": 0.25,
        "area": 0.32,
        "speed": [
          0.8,
          1.4
        ],
        "life": [
          0.4,
          0.8
        ],
        "wiggle": 0.25,
        "shape": "square",
        "size": 2
      }
    ],
    "pivot": [
      0.5,
      0.86
    ],
    "supersample": 1,
    "cleanup": true,
    "outline": "outside",
    "outlineColor": "$lookOutline",
    "line": 1,
    "dither": 0.35
  }
});
