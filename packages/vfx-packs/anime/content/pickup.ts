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
        "#b06018",
        "#f6b828",
        "#fff288",
        "#ffffff"
      ],
      "alt": [
        "#ff7a2a",
        "#ffe054",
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
        "t1": 0.58,
        "glow": 0.5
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
        "glow": 0.5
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
        "shape": "star",
        "size": 5,
        "t0": 0.08,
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
