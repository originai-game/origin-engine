import { file } from '@origingame/engine/author';
// Impact Spark: At the strike point.
export default file.vfx2d({
  "recipe": {
    "name": "Impact Spark",
    "w": 40,
    "h": 40,
    "frames": 10,
    "fps": 18,
    "loop": false,
    "seed": 101,
    "ramps": {
      "main": [
        "#c47c28",
        "#fcd84c",
        "#ffffff"
      ],
      "alt": [
        "#6c9cc0",
        "#b4e8fc",
        "#ffffff"
      ],
      "spark": [
        "#c47c28",
        "#fcd84c",
        "#ffffff"
      ]
    },
    "layers": [
      {
        "type": "star",
        "ramp": "$main",
        "points": 4,
        "r": 0.76,
        "inner": 0.32,
        "sharp": 0.7,
        "pop": 0.22,
        "hollow": 0.85
      },
      {
        "type": "ring",
        "ramp": "$alt",
        "r0": 0.22,
        "r1": 0.92,
        "th": 0.1,
        "breakup": 0.45,
        "t0": 0.05,
        "t1": 0.7
      },
      {
        "type": "particles",
        "ramp": "$spark",
        "mode": "burst",
        "count": 8,
        "speed": [
          1.5,
          2.4
        ],
        "drag": 2.5,
        "life": [
          0.3,
          0.6
        ],
        "shape": "square",
        "size": 3,
        "t0": 0.04
      },
      {
        "type": "flash",
        "ramp": "$spark",
        "r": 0.42,
        "dur": 0.12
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
