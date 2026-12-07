import { file } from '@origingame/engine/author';
// Step Dust: At feet on jump or landing.
export default file.vfx2d({
  "recipe": {
    "name": "Step Dust",
    "w": 40,
    "h": 24,
    "frames": 10,
    "fps": 16,
    "loop": false,
    "seed": 107,
    "ramps": {
      "main": [
        "#5c3424",
        "#a06840",
        "#dcb484"
      ]
    },
    "layers": [
      {
        "type": "puffs",
        "ramp": "$main",
        "count": 6,
        "spread": 0.75,
        "flat": 0.24,
        "rise": 0.14,
        "r0": 0.12,
        "r1": 0.26,
        "life": [
          0.45,
          0.85
        ],
        "emit": 0.08,
        "dir": -90,
        "cone": 160,
        "speed": 1.1,
        "decay": 0.5,
        "y": 0.55
      },
      {
        "type": "particles",
        "ramp": "$main",
        "mode": "burst",
        "count": 5,
        "y": 0.55,
        "dir": -90,
        "spread": 140,
        "speed": [
          0.9,
          1.5
        ],
        "gravity": 2.2,
        "drag": 1.2,
        "ground": 0.7,
        "life": [
          0.3,
          0.55
        ],
        "shape": "square",
        "size": 2
      }
    ],
    "pivot": [
      0.5,
      0.85
    ],
    "supersample": 1,
    "cleanup": true,
    "outline": "outside",
    "outlineColor": "$lookOutline",
    "line": 1,
    "dither": 0.35
  }
});
