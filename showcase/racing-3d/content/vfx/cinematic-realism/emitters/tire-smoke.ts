import { file, ref } from '@origingame/engine/author';

export default file.particles({
  "look": { "kind": "medium", "phase": 0.12 },
  "angularVelocity": [
    -25,
    25
  ],
  "color": [
    0.64,
    0.66,
    0.69,
    1
  ],
  "colorOverLife": [
    [
      0,
      [
        1,
        1,
        1,
        0
      ]
    ],
    [
      0.04,
      [
        1,
        1,
        1,
        0.32
      ]
    ],
    [
      0.5,
      [
        1,
        1,
        1,
        0.09
      ]
    ],
    [
      1,
      [
        1,
        1,
        1,
        0
      ]
    ]
  ],
  "drag": 1.7999999523162842,
  "duration": 2,
  "gravity": [
    0,
    0.3499999940395355,
    0
  ],
  "lifetime": [
    1.2000000476837158,
    2.200000047683716
  ],
  "maxParticles": 512,
  "noise": {
    "frequency": 0.699999988079071,
    "scroll": 0.30000001192092896,
    "strength": 0.30000001192092896
  },
  // A stationary burnout still smokes. In motion, keep the puffs overlapping per metre.
  "rate": 24,
  "rateOverDistance": 7,
  "rotation": [
    0,
    360
  ],
  "shape": {
    "kind": "cone",
    "angleDegrees": 70,
    "radius": 0.10000000149011612
  },
  "sheet": {
    "blend": true,
    "columns": 16,
    "directions": 4,
    "mode": {
      "kind": "life",
      "cycles": 1
    },
    "rows": 16
  },
  "size": [
    0.95,
    1.4
  ],
  "sizeOverLife": [
    [
      0,
      0.7
    ],
    [
      0.22,
      1.65
    ],
    [
      1,
      2.5999999046325684
    ]
  ],
  "softDistance": 0.24,
  "speed": [
    0.5,
    1.600000023841858
  ],
  "texture": ref("base/vfx/cinematic-realism/textures/dust"),
  "wind": 1
});
