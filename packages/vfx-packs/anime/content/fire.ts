import { file } from '@origingame/engine/author';
// Flame Loop: Loops at a brazier or torch base.
export default file.vfx2d({
  "recipe": {
    "name": "Flame Loop",
    "w": 96,
    "h": 128,
    "frames": 14,
    "fps": 14,
    "loop": true,
    "seed": 105,
    "ramps": {
      "main": [
        "#6e1d36",
        "#df4426",
        "#ffaa2e",
        "#fff8d2"
      ],
      "spark": [
        "#ff7a2a",
        "#ffe054",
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
        "y": 0.82,
        "glow": 0.5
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
        "shape": "star",
        "size": 4,
        "glow": 0.5
      }
    ],
    "pivot": [
      0.5,
      0.86
    ],
    "supersample": 4,
    "cleanup": false,
    "outline": "outside",
    "outlineColor": "$lookOutline",
    "line": 2,
    "innerLine": 1
  }
});
