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
        "speed": 1,
        "t1": 0.87,
        "count": 12,
        "len": 1.55,
        "angle": 0,
        "spanY": 0.94
      },
      {
        "type": "particles",
        "ramp": "$spark",
        "mode": "spray",
        "count": 8,
        "x": 0.62,
        "area": 0.42,
        "emit": 0.22,
        "dir": 180,
        "spread": 18,
        "speed": [
          2.4,
          4.2
        ],
        "drag": 1.5,
        "life": [
          0.3,
          0.55
        ],
        "shape": "square",
        "size": [2, 1]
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
