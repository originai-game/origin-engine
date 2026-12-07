import { file } from '@origingame/engine/author';
// Dash Burst: Behind a dashing actor; +x forward.
export default file.vfx2d({
  "recipe": {
    "name": "Dash Burst",
    "w": 56,
    "h": 32,
    "frames": 10,
    "fps": 18,
    "loop": false,
    "seed": 108,
    "ramps": {
      "main": [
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
        "type": "streaks",
        "ramp": "$main",
        "mode": "speed",
        "count": 8,
        "len": 0.85,
        "th": 0.06,
        "dir": 180,
        "speed": 2.6,
        "spanY": 0.55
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
        "shape": "square",
        "size": 4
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
