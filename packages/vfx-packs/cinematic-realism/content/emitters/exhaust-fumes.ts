import { file, ref } from '@origingame/engine/author';

export default file.particles({
  "color": [
    0.949999988079071,
    0.949999988079071,
    0.9800000190734863,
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
      0.085,
      [
        1,
        1,
        1,
        0.52
      ]
    ],
    [
      0.42,
      [
        1,
        1,
        1,
        0.24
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
  "drag": 2,
  "duration": 2,
  "gravity": [
    0,
    0.25,
    0
  ],
  "lifetime": [
    1,
    1.7999999523162842
  ],
  "maxParticles": 48,
  "noise": {
    "frequency": 1.8,
    "scroll": 0.6,
    "strength": 0.32
  },
  "rate": 20,
  "rotation": [
    0,
    360
  ],
  "shape": {
    "kind": "cone",
    "angleDegrees": 12,
    "radius": 0.019999999552965164
  },
  "sheet": {
    "blend": true,
    "columns": 16,
    "frames": 64,
    "mode": {
      "kind": "life",
      "cycles": 1
    },
    "rows": 4
  },
  "size": [
    0.18,
    0.26
  ],
  "sizeOverLife": [
    [
      0,
      0.76
    ],
    [
      0.34,
      2.4
    ],
    [
      1,
      4
    ]
  ],
  "softDistance": 0.10000000149011612,
  "speed": [
    0.95,
    1.56
  ],
  "texture": ref("base/vfx/cinematic-realism/textures/dust"),
  "wind": 1
});
