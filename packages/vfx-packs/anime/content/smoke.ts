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
        "#30345c",
        "#6c74a0",
        "#c8d0ec"
      ]
    },
    "layers": [
      {
        "type": "puffs",
        "ramp": "$main",
        "count": 7,
        "spread": 0.36,
        "y": 0.25,
        "rise": 0.52,
        "gain": 0.94,
        "r0": 0.22,
        "r1": 0.48,
        "life": [
          0.55,
          0.95
        ],
        "emit": 0.04,
        "decay": 0.38,
        "dissolve": 0.83,
        "flat": 0.8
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
