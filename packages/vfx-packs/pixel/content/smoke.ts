import { file } from '@origingame/engine/author';
// Smoke Puff: Where a vent or impact puffs smoke.
export default file.vfx2d({
  "recipe": {
    "name": "Smoke Puff",
    "w": 40,
    "h": 40,
    "frames": 14,
    "fps": 14,
    "loop": false,
    "seed": 106,
    "ramps": {
      "main": [
        "#2c2a3a",
        "#5c5a6c",
        "#9896a4"
      ]
    },
    "layers": [
      {
        "type": "puffs",
        "ramp": "$main",
        "count": 7,
        "spread": 0.36,
        "rise": 0.25,
        "r0": 0.18,
        "r1": 0.38,
        "life": [
          0.55,
          0.95
        ],
        "emit": 0.1,
        "decay": 0.48,
        "flat": 0.8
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
