import { file } from '@origingame/engine/author';
// Critical Impact: At a heavy strike; pair with hitStop.
export default file.vfx2d({
  "recipe": {
    "name": "Critical Impact",
    "w": 56,
    "h": 56,
    "frames": 12,
    "fps": 18,
    "loop": false,
    "seed": 102,
    "ramps": {
      "main": [
        "#6c1c2c",
        "#d84828",
        "#f89c34",
        "#fff4b8"
      ],
      "alt": [
        "#c47c28",
        "#fcd84c",
        "#ffffff"
      ],
      "spark": [
        "#6c9cc0",
        "#b4e8fc",
        "#ffffff"
      ]
    },
    "layers": [
      {
        "type": "rays",
        "ramp": "$alt",
        "count": 10,
        "r": 0.95,
        "width": 0.14,
        "gain": 0.85,
        "t1": 0.55
      },
      {
        "type": "star",
        "ramp": "$main",
        "points": 6,
        "r": 0.88,
        "inner": 0.3,
        "sharp": 0.8,
        "pop": 0.2,
        "hollow": 0.85
      },
      {
        "type": "ring",
        "ramp": "$spark",
        "r0": 0.25,
        "r1": 0.98,
        "th": 0.11,
        "breakup": 0.55,
        "t0": 0.06,
        "t1": 0.75
      },
      {
        "type": "particles",
        "ramp": "$spark",
        "mode": "burst",
        "count": 12,
        "speed": [
          1.8,
          2.8
        ],
        "drag": 2.2,
        "life": [
          0.35,
          0.68
        ],
        "shape": "square",
        "size": 3,
        "t0": 0.05
      },
      {
        "type": "flash",
        "ramp": "$spark",
        "r": 0.55,
        "dur": 0.14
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
