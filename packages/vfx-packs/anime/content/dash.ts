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
        "mode": "claw",
        "count": 5,
        "len": 2.8,
        "th": 3,
        "gap": 0.19,
        "angle": 180,
        "curve": 0.12,
        "stagger": 0.035,
        "glow": 0.5
      },
      {
        "type": "particles",
        "ramp": "$spark",
        "mode": "spray",
        "count": 8,
        "x": 0.85,
        "area": 0.55,
        "emit": 0.16,
        "dir": 180,
        "spread": 18,
        "speed": [
          2.8,
          4.8
        ],
        "drag": 1.3,
        "life": [
          0.3,
          0.74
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
