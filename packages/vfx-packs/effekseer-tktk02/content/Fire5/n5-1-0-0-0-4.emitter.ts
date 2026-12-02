import { file } from '@origingame/engine/author';
// Effekseer node 5.1.0.0.0.4 "Glow1"
export default file.particles({
  "maxParticles": 188,
  "shape": {
    "kind": "box",
    "halfExtents": [
      0.001,
      0.25,
      0.001
    ]
  },
  "spread": 0.0,
  "rate": 2400.0,
  "duration": 0.0208,
  "looping": false,
  "lifetime": [
    0.5,
    0.5
  ],
  "speed": [
    2.25,
    6.75
  ],
  "speedOverLife": [
    [
      0.0,
      2.5559
    ],
    [
      0.2344,
      1.64
    ],
    [
      0.4531,
      0.9806
    ],
    [
      0.625,
      0.6061
    ],
    [
      0.8125,
      0.3417
    ],
    [
      0.8281,
      0.273
    ],
    [
      0.8438,
      0.0
    ],
    [
      1.0,
      0.0
    ]
  ],
  "size": [
    3.125,
    4.375
  ],
  "colorOverLife": [
    [
      0.0,
      [
        1.0,
        0.0478,
        0.0104,
        0.0
      ]
    ],
    [
      0.3333,
      [
        1.0,
        0.0233,
        0.0104,
        0.1255
      ]
    ],
    [
      0.5,
      [
        1.0,
        0.0175,
        0.0104,
        0.1255
      ]
    ],
    [
      1.0,
      [
        1.0,
        0.0104,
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
        0.2195,
        0.0478,
        0.0
      ]
    ],
    [
      0.1562,
      [
        1.0,
        0.1538,
        0.0335,
        0.0588
      ]
    ],
    [
      0.3333,
      [
        1.0,
        0.107,
        0.0233,
        0.1255
      ]
    ],
    [
      0.5,
      [
        1.0,
        0.0802,
        0.0175,
        0.1255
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
  "texture": {
    "$ogRef": "base/vfx/effekseer-tktk02/textures/Particle02"
  },
  "look": {"kind": "emissive"}
});
