import { file } from '@origingame/engine/author';
// Effekseer node 0.0.1.0.0.0.0.0 "Light"
export default file.particles({
  "maxParticles": 675,
  "shape": {
    "kind": "point"
  },
  "spread": 0.0,
  "rate": 1799.97,
  "duration": 0.3,
  "looping": false,
  "lifetime": [
    0.1667,
    0.4333
  ],
  "speed": [
    0.0,
    0.0
  ],
  "size": [
    24.0,
    40.0
  ],
  "sizeOverLife": [
    [
      0.0,
      1.0
    ],
    [
      0.2188,
      0.7577
    ],
    [
      0.4531,
      0.5403
    ],
    [
      0.7031,
      0.3472
    ],
    [
      1.0,
      0.1562
    ]
  ],
  "colorOverLife": [
    [
      0.0,
      [
        0.2195,
        0.0478,
        0.5356,
        0.0314
      ]
    ],
    [
      0.8333,
      [
        0.2195,
        0.0478,
        0.5356,
        0.0314
      ]
    ],
    [
      1.0,
      [
        0.2195,
        0.0478,
        0.5356,
        0.0
      ]
    ]
  ],
  "texture": {
    "$ogRef": "base/vfx/effekseer-pierre01/textures/Particle_Soft"
  },
  "look": {"kind": "emissive"}
});
