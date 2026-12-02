import { file } from '@origingame/engine/author';
// Effekseer node 0.0.0.0.0.7 "Flash"
export default file.particles({
  "maxParticles": 19,
  "shape": {
    "kind": "point"
  },
  "spread": 0.0,
  "rate": 0.0,
  "bursts": [
    {
      "time": 0.0,
      "count": 3,
      "cycles": 5,
      "interval": 0.0167
    }
  ],
  "duration": 0.0833,
  "looping": false,
  "lifetime": [
    0.2,
    0.2
  ],
  "speed": [
    6.113,
    6.113
  ],
  "size": [
    20.0,
    20.0
  ],
  "sizeOverLife": [
    [
      0.0,
      1.0
    ],
    [
      0.25,
      0.8425
    ],
    [
      0.5,
      0.73
    ],
    [
      0.75,
      0.6625
    ],
    [
      1.0,
      0.64
    ]
  ],
  "colorOverLife": [
    [
      0.0,
      [
        1.0,
        1.0,
        1.0,
        0.0
      ]
    ],
    [
      0.125,
      [
        1.0,
        1.0,
        1.0,
        0.1757
      ]
    ],
    [
      0.25,
      [
        1.0,
        1.0,
        1.0,
        0.3012
      ]
    ],
    [
      1.0,
      [
        1.0,
        1.0,
        1.0,
        0.0
      ]
    ]
  ],
  "rotation": [
    -360.0,
    360.0
  ],
  "texture": {
    "$ogRef": "base/vfx/effekseer-pierre01/textures/Particle_Soft"
  },
  "look": {"kind": "emissive"}
});
