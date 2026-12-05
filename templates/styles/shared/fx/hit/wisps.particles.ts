import { file, ref } from '@origingame/engine/author';

export default file.particles({
  "bursts": [
    {
      "count": 5,
      "cycles": 1,
      "interval": 0,
      "time": 0
    }
  ],
  "colorOverLife": [
    [
      0,
      [
        1.5,
        1.5,
        1.5,
        0
      ]
    ],
    [
      0.2,
      [
        1.5,
        1.5,
        1.5,
        0.85
      ]
    ],
    [
      0.7,
      [
        1.1,
        1.1,
        1.1,
        0.6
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
    0.8,
    1.2
  ],
  "maxParticles": 10,
  "shape": {
    "kind": "box",
    "halfExtents": [
      38,
      10,
      0
    ]
  },
  "size": [
    70,
    110
  ],
  "sizeOverLife": [
    [
      0,
      0.4
    ],
    [
      0.3,
      1
    ],
    [
      1,
      0.8
    ]
  ],
  "speed": [
    40,
    90
  ],
  "look": {
    "kind": "emissive"
  },
  "looping": false,
  "rate": 0,
  "duration": 0.1,
  "gravity": [
    0,
    60,
    0
  ],
  "spread": 12,
  "rotation": [
    -12,
    12
  ],
  "texture": ref("@styles/shared/fx/wisp.png")
});
