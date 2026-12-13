import { file } from '@origingame/engine/author';
// Smoke Puff: Where a vent or impact puffs smoke.
export default file.vfx2d({
  "recipe": {
    "name": "Smoke Puff",
    "w": 112,
    "h": 112,
    "frames": 14,
    "fps": 14,
    "loop": false,
    "seed": 106,
    "ramps": {
      "main": [
        "#372064",
        "#7540de",
        "#ff8eee"
      ],
      "spark": [
        "#4030cc",
        "#24d8ff",
        "#c8ffff"
      ]
    },
    "layers": [
      {
        "type": "puffs",
        "ramp": "$main",
        "count": 7,
        "spread": 0.36,
        "y": 0.26,
        "rise": 0.57,
        "gain": 0.94,
        "glow": 0.36,
        "r0": 0.18,
        "r1": 0.46,
        "life": [
          0.55,
          0.95
        ],
        "emit": 0.1,
        "decay": 0.48,
        "flat": 0.8
      },
      {
        "type": "particles",
        "ramp": "$spark",
        "mode": "rise",
        "count": 12,
        "y": 0.42,
        "area": 0.46,
        "emit": 0.28,
        "speed": [0.8, 1.54],
        "life": [0.4, 0.66],
        "shape": "diamond",
        "size": [4, 1],
        "glow": 1.1
      }
    ],
    "supersample": 4,
    "cleanup": false,
    "outline": "none"
  }
});
