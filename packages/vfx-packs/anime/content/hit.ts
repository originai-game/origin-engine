import { file } from '@origingame/engine/author';
// Impact Spark: At the strike point.
export default file.vfx2d({
  "recipe": {
    "name": "Impact Spark",
    "w": 112,
    "h": 112,
    "frames": 10,
    "fps": 18,
    "loop": false,
    "seed": 101,
    "ramps": {
      "main": [
        "#ff7a2a",
        "#ffe054",
        "#ffffff"
      ],
      "alt": [
        "#4872c8",
        "#9cd8ff",
        "#ffffff"
      ],
      "spark": [
        "#ff7a2a",
        "#ffe054",
        "#ffffff"
      ]
    },
    "layers": [
      {
        "type": "star",
        "ramp": "$main",
        "points": 8,
        "r": 0.76,
        "inner": 0.32,
        "sharp": 0.7,
        "pop": 0.22,
        "hollow": 0.85,
        "glow": 0.5
      },
      {
        "type": "ring",
        "ramp": "$alt",
        "r0": 0.22,
        "r1": 0.92,
        "th": 0.1,
        "breakup": 0.45,
        "t0": 0.05,
        "t1": 0.7,
        "glow": 0.5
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
        "shape": "star",
        "size": 6,
        "t0": 0.04,
        "glow": 0.5
      },
      {
        "type": "flash",
        "ramp": "$spark",
        "r": 0.42,
        "dur": 0.12,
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
