import { file } from '@origingame/engine/author';
// Effekseer node 0.6.2.0.0.1.0 "Light"
export default file.particles({
  "maxParticles": 11,
  "shape": {
    "kind": "box",
    "halfExtents": [
      0.001,
      0.9998,
      0.0222
    ]
  },
  "spread": 0.3626,
  "rate": 15.0,
  "duration": 1.0,
  "looping": true,
  "lifetime": [
    0.5,
    0.5
  ],
  "speed": [
    17.5071,
    27.5045
  ],
  "speedOverLife": [
    [
      0.0,
      0.9134
    ],
    [
      0.2656,
      1.3914
    ],
    [
      0.3906,
      1.4537
    ],
    [
      0.5312,
      1.3865
    ],
    [
      0.7812,
      0.9413
    ],
    [
      0.7969,
      0.634
    ],
    [
      0.8125,
      0.0
    ],
    [
      1.0,
      0.0
    ]
  ],
  "size": [
    4.0,
    4.0
  ],
  "sizeOverLife": [
    [
      0.0,
      1.0
    ],
    [
      1.0,
      0.625
    ]
  ],
  "colorOverLife": [
    [
      0.0,
      [
        0.231,
        0.2195,
        1.0,
        0.0
      ]
    ],
    [
      0.1,
      [
        0.231,
        0.2195,
        1.0,
        0.1255
      ]
    ],
    [
      0.3333,
      [
        0.231,
        0.2195,
        1.0,
        0.1255
      ]
    ],
    [
      1.0,
      [
        0.231,
        0.2195,
        1.0,
        0.0
      ]
    ]
  ],
  "texture": {
    "$ogRef": "base/vfx/effekseer-pierre02/textures/Particle_Soft"
  },
  "look": {"kind": "emissive"}
});
