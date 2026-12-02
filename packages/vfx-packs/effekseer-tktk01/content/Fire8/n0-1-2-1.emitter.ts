import { file } from '@origingame/engine/author';
// Effekseer node 0.1.2.1 "炎高速"
export default file.particles({
  "maxParticles": 375,
  "shape": {
    "kind": "box",
    "halfExtents": [
      4.0,
      0.001,
      0.001
    ]
  },
  "spread": 0.0,
  "rate": 6000.0,
  "duration": 0.05,
  "looping": false,
  "lifetime": [
    0.0167,
    0.8333
  ],
  "speed": [
    7.0588,
    11.7647
  ],
  "speedOverLife": [
    [
      0.0,
      3.6952
    ],
    [
      0.25,
      1.7411
    ],
    [
      0.375,
      1.0269
    ],
    [
      0.5,
      0.5001
    ],
    [
      0.625,
      0.1608
    ],
    [
      0.75,
      0.0091
    ],
    [
      0.875,
      0.0448
    ],
    [
      1.0,
      0.2582
    ]
  ],
  "size": [
    2.5,
    2.5
  ],
  "sizeOverLife": [
    [
      0.0,
      0.4
    ],
    [
      1.0,
      1.0
    ]
  ],
  "colorOverLife": [
    [
      0.0,
      [
        1.0,
        0.0104,
        0.0023,
        0.098
      ]
    ],
    [
      1.0,
      [
        1.0,
        0.0478,
        0.0104,
        0.0
      ]
    ]
  ],
  "randomColorOverLife": [
    [
      0.0,
      [
        1.0,
        0.0104,
        0.0023,
        0.098
      ]
    ],
    [
      0.2656,
      [
        1.0,
        0.0667,
        0.0145,
        0.072
      ]
    ],
    [
      0.5156,
      [
        1.0,
        0.1718,
        0.0374,
        0.0475
      ]
    ],
    [
      0.7656,
      [
        1.0,
        0.3321,
        0.0723,
        0.023
      ]
    ],
    [
      1.0,
      [
        1.0,
        0.5356,
        0.1166,
        0.0
      ]
    ]
  ],
  "rotation": [
    -180.0,
    180.0
  ],
  "texture": {
    "$ogRef": "base/vfx/effekseer-tktk01/textures/Particle02"
  },
  "look": {"kind": "emissive"}
});
