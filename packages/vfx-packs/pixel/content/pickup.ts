import { file } from '@origingame/engine/author';
// Reward Sparkle: Where a collectible is picked up.
export default file.vfx2d({
  "recipe": {
    "name": "Reward Sparkle",
    "w": 40,
    "h": 40,
    "frames": 12,
    "fps": 18,
    "loop": false,
    "seed": 114,
    "ramps": {
      "main": [
        "#8e5218",
        "#e8a828",
        "#fcf078",
        "#ffffff"
      ],
      "alt": [
        "#c47c28",
        "#fcd84c",
        "#ffffff"
      ]
    },
    "layers": [
      {
        "type": "rays",
        "ramp": "$alt",
        "count": 8,
        "r": 0.82,
        "width": 0.15,
        "gain": 0.65,
        "t1": 0.58
      },
      {
        "type": "star",
        "ramp": "$main",
        "points": 4,
        "r": 0.68,
        "inner": 0.28,
        "sharp": 0.6,
        "pop": 0.26,
        "hollow": 0.7
      },
      {
        "type": "particles",
        "ramp": "$main",
        "mode": "burst",
        "count": 8,
        "speed": [
          1.2,
          1.9
        ],
        "drag": 2.8,
        "life": [
          0.35,
          0.62
        ],
        "shape": "square",
        "size": 2,
        "t0": 0.08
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
