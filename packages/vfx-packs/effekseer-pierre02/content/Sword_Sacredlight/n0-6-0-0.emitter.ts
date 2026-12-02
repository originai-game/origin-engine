import { file } from '@origingame/engine/author';
// Effekseer node 0.6.0.0 "Light"
export default file.particles({
  "maxParticles": 65,
  "shape": {
    "kind": "box",
    "halfExtents": [
      1.6717,
      3.3831,
      0.001
    ]
  },
  "spread": 113.4542,
  "rate": 0.0,
  "bursts": [
    {
      "time": 0.0,
      "count": 13,
      "cycles": 4,
      "interval": 0.0417
    }
  ],
  "duration": 0.1417,
  "looping": false,
  "lifetime": [
    0.6667,
    0.8333
  ],
  "speed": [
    2.6182,
    10.1025
  ],
  "speedOverLife": [
    [
      0.0,
      0.4816
    ],
    [
      0.25,
      0.851
    ],
    [
      0.5,
      1.0909
    ],
    [
      0.75,
      1.1944
    ],
    [
      1.0,
      1.1632
    ]
  ],
  "size": [
    32.0,
    32.0
  ],
  "sizeOverLife": [
    [
      0.0,
      0.5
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
        0.7519,
        0.6388,
        0.0
      ]
    ],
    [
      0.2667,
      [
        1.0,
        0.7519,
        0.6388,
        0.0157
      ]
    ],
    [
      0.3333,
      [
        1.0,
        0.7519,
        0.6388,
        0.0157
      ]
    ],
    [
      1.0,
      [
        1.0,
        0.7519,
        0.6388,
        0.0
      ]
    ]
  ],
  "randomColorOverLife": [
    [
      0.0,
      [
        1.0,
        0.8671,
        0.8751,
        0.0
      ]
    ],
    [
      0.2667,
      [
        1.0,
        0.8671,
        0.8751,
        0.0784
      ]
    ],
    [
      0.3333,
      [
        1.0,
        0.8671,
        0.8751,
        0.0784
      ]
    ],
    [
      1.0,
      [
        1.0,
        0.8671,
        0.8751,
        0.0
      ]
    ]
  ],
  "texture": {
    "$ogRef": "base/vfx/effekseer-pierre02/textures/Particle_Soft"
  },
  "look": {"kind": "emissive"}
});
