import { file } from '@origingame/engine/author';
// Dash Burst: Behind a dashing actor; +x forward.
export default file.vfx2d({
  "recipe": {
    "name": "Dash Burst",
    "w": 144,
    "h": 80,
    "frames": 10,
    "fps": 18,
    "loop": false,
    "seed": 108,
    "ramps": {
      "main": [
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
        "type": "streaks",
        "ramp": "$main",
        "mode": "speed",
        "count": 8,
        "len": 0.85,
        "th": 0.06,
        "dir": 180,
        "speed": 2.6,
        "spanY": 0.55,
        "glow": 0.5
      },
      {
        "type": "particles",
        "ramp": "$spark",
        "mode": "spray",
        "count": 8,
        "x": 0.3,
        "area": 0.35,
        "dir": 180,
        "spread": 18,
        "speed": [
          1.5,
          2.3
        ],
        "drag": 2.8,
        "life": [
          0.3,
          0.55
        ],
        "shape": "streak",
        "size": 8,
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
