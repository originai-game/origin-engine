import { file } from '@origingame/engine/author';
// Effekseer node 0.7.0.1.0.0.1.13.0.0.0.0.0 "Light"
export default file.particles({
  "maxParticles": 4096,
  "shape": {
    "kind": "point"
  },
  "spread": 0.0,
  "rate": 118798.0156,
  "duration": 0.18,
  "looping": false,
  "lifetime": [
    0.0333,
    0.0667
  ],
  "speed": [
    0.0,
    0.0
  ],
  "size": [
    8.4,
    14.0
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
        0.0461,
        0.0892,
        0.5356,
        0.0353
      ]
    ],
    [
      1.0,
      [
        0.0461,
        0.0892,
        0.5356,
        0.0
      ]
    ]
  ],
  "texture": {
    "$ogRef": "base/vfx/effekseer-pierre02/textures/Particle_Soft"
  },
  "look": {"kind": "emissive"}
});
