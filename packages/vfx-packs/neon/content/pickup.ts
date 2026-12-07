import { file } from '@origingame/engine/author';
// Reward Sparkle: Where a collectible is picked up.
export default file.vfx2d({
  "recipe": {
    "name": "Reward Sparkle",
    "w": 96,
    "h": 96,
    "frames": 12,
    "fps": 18,
    "loop": false,
    "seed": 114,
    "ramps": {
      "main": [
        "#cc8800",
        "#ffe630",
        "#ffffcc",
        "#ffffff"
      ],
      "alt": [
        "#00a8ff",
        "#36f1ff",
        "#e8ffff"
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
        "t1": 0.58,
        "glow": 1.4
      },
      {
        "type": "star",
        "ramp": "$main",
        "points": 4,
        "r": 0.68,
        "inner": 0.28,
        "sharp": 0.6,
        "pop": 0.26,
        "hollow": 0.7,
        "glow": 1.4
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
        "shape": "diamond",
        "size": 5,
        "t0": 0.08,
        "glow": 1.4
      }
    ],
    "supersample": 4,
    "cleanup": false,
    "outline": "none"
  }
});
