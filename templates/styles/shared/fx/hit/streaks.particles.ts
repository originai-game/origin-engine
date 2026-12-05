import { file, ref } from '@origingame/engine/author';

export default file.particles({
  "bursts": [
    {
      "count": 14,
      "cycles": 1,
      "interval": 0,
      "time": 0
    }
  ],
  "colorOverLife": [
    [
      0,
      [
        2.2,
        2.2,
        2.2,
        1
      ]
    ],
    [
      0.6,
      [
        1.4,
        1.4,
        1.4,
        0.9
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
  "lifetime": [
    0.2,
    0.4
  ],
  "maxParticles": 28,
  "shape": {
    "kind": "sphere",
    "radius": 18,
    "surface": true
  },
  "size": [
    46,
    84
  ],
  "sizeOverLife": [
    [
      0,
      1
    ],
    [
      1,
      0.3
    ]
  ],
  "speed": [
    380,
    860
  ],
  "look": {
    "kind": "emissive"
  },
  "looping": false,
  "rate": 0,
  "duration": 0.1,
  "align": {
    "kind": "velocity",
    "stretch": 0
  },
  "drag": 5,
  "spread": 180,
  "texture": ref("@styles/shared/fx/streak.png")
});
