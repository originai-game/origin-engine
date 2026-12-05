import { file, ref } from '@origingame/engine/author';

export default file.particles({
  "angularVelocity": [
    -60,
    60
  ],
  "bursts": [
    {
      "count": 12,
      "cycles": 1,
      "interval": 0,
      "time": 0
    }
  ],
  "colorOverLife": [
    [
      0,
      [
        1.6,
        1.6,
        1.6,
        0
      ]
    ],
    [
      0.15,
      [
        1.6,
        1.6,
        1.6,
        1
      ]
    ],
    [
      0.7,
      [
        1.2,
        1.2,
        1.2,
        1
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
  "drag": 1.2,
  "gravity": [
    0,
    90,
    0
  ],
  "lifetime": [
    0.7,
    1.15
  ],
  "maxParticles": 16,
  "rotation": [
    0,
    45
  ],
  "shape": {
    "kind": "sphere",
    "radius": 34,
    "surface": false
  },
  "size": [
    18,
    34
  ],
  "sizeOverLife": [
    [
      0,
      0.3
    ],
    [
      0.2,
      1
    ],
    [
      0.45,
      0.5
    ],
    [
      0.7,
      1
    ],
    [
      1,
      0
    ]
  ],
  "speed": [
    30,
    120
  ],
  "spread": 60,
  "look": {
    "kind": "emissive"
  },
  "looping": false,
  "rate": 0,
  "duration": 0.1,
  "texture": ref("@styles/shared/fx/sparkle.png")
});
