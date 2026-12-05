import { file, ref } from '@origingame/engine/author';

export default file.particles({
  "align": {
    "kind": "velocity",
    "stretch": 0.07
  },
  "bursts": [
    {
      "count": 16,
      "cycles": 1,
      "interval": 0,
      "time": 0
    }
  ],
  "colorOverLife": [
    [
      0,
      [
        2,
        2,
        2,
        1
      ]
    ],
    [
      0.6,
      [
        1.3,
        1.3,
        1.3,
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
  "drag": 5,
  "lifetime": [
    0.22,
    0.42
  ],
  "maxParticles": 24,
  "shape": {
    "kind": "sphere",
    "radius": 14,
    "surface": true
  },
  "size": [
    9,
    15
  ],
  "sizeOverLife": [
    [
      0,
      1
    ],
    [
      1,
      0.15
    ]
  ],
  "speed": [
    420,
    900
  ],
  "spread": 180,
  "look": {
    "kind": "emissive"
  },
  "looping": false,
  "rate": 0,
  "duration": 0.1,
  "texture": ref("@styles/shared/fx/ray.png")
});
