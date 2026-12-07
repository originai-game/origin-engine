import { file } from '@origingame/engine/author';
// Critical Impact: At a heavy strike; pair with hitStop.
export default file.vfx2d({
  "recipe": {
    "name": "Critical Impact",
    "w": 144,
    "h": 144,
    "frames": 12,
    "fps": 18,
    "loop": false,
    "seed": 102,
    "ramps": {
      "main": [
        "#6e1d36",
        "#df4426",
        "#ffaa2e",
        "#fff8d2"
      ],
      "alt": [
        "#ff7a2a",
        "#ffe054",
        "#ffffff"
      ],
      "spark": [
        "#4872c8",
        "#9cd8ff",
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
        "t1": 0.55,
        "glow": 0.5
      },
      {
        "type": "star",
        "ramp": "$main",
        "points": 10,
        "r": 0.88,
        "inner": 0.3,
        "sharp": 0.8,
        "pop": 0.2,
        "hollow": 0.85,
        "glow": 0.5
      },
      {
        "type": "ring",
        "ramp": "$spark",
        "r0": 0.25,
        "r1": 0.98,
        "th": 0.11,
        "breakup": 0.55,
        "t0": 0.06,
        "t1": 0.75,
        "glow": 0.5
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
        "shape": "star",
        "size": 7,
        "t0": 0.05,
        "glow": 0.5
      },
      {
        "type": "flash",
        "ramp": "$spark",
        "r": 0.55,
        "dur": 0.14,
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
