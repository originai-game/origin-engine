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
        "#0088ff",
        "#36f1ff",
        "#e0ffff"
      ],
      "spark": [
        "#8024ff",
        "#ff32cb",
        "#fff1ff"
      ]
    },
    "layers": [
      {
        "type": "streaks",
        "ramp": "$main",
        "mode": "speed",
        "speed": 1,
        "t1": 0.87,
        "count": 20,
        "len": 1.85,
        "angle": 0,
        "spanY": 1.05,
        "glow": 1.4
      },
      {
        "type": "particles",
        "ramp": "$spark",
        "mode": "spray",
        "count": 14,
        "x": 0.85,
        "emit": 0.3,
        "area": 0.38,
        "dir": 180,
        "spread": 18,
        "speed": [
          2.2,
          4.8
        ],
        "drag": 1.1,
        "life": [
          0.3,
          0.72
        ],
        "shape": "streak",
        "size": 8,
        "glow": 1.4
      }
    ],
    "supersample": 4,
    "cleanup": false,
    "outline": "none"
  }
});
