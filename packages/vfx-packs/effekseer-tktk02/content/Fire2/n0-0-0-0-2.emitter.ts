import { file } from '@origingame/engine/author';
// Effekseer node 0.0.0.0.2 "LineGlow"
export default file.particles({
  "maxParticles": 250,
  "shape": {
    "kind": "box",
    "halfExtents": [
      0.001,
      0.25,
      0.001
    ]
  },
  "spread": 0.0,
  "rate": 1200.0,
  "duration": 0.1667,
  "looping": false,
  "lifetime": [
    0.5,
    0.5
  ],
  "speed": [
    2.5,
    7.5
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
    4.1667,
    4.1667
  ],
  "heightOverLife": [
    [
      0.0,
      0.3
    ],
    [
      1.0,
      0.3
    ]
  ],
  "align": {
    "kind": "upright",
    "axis": [
      0.0,
      1.0,
      0.0
    ]
  },
  "colorOverLife": [
    [
      0.0,
      [
        1.0,
        0.2195,
        0.0023,
        0.0
      ]
    ],
    [
      0.3333,
      [
        1.0,
        0.1028,
        0.0015,
        0.251
      ]
    ],
    [
      0.5,
      [
        1.0,
        0.0619,
        0.0012,
        0.251
      ]
    ],
    [
      0.75,
      [
        1.0,
        0.021,
        0.0008,
        0.1255
      ]
    ],
    [
      1.0,
      [
        1.0,
        0.0023,
        0.0005,
        0.0
      ]
    ]
  ],
  "randomColorOverLife": [
    [
      0.0,
      [
        1.0,
        0.5295,
        0.0104,
        0.0
      ]
    ],
    [
      0.1719,
      [
        1.0,
        0.377,
        0.0085,
        0.1294
      ]
    ],
    [
      0.3333,
      [
        1.0,
        0.259,
        0.007,
        0.251
      ]
    ],
    [
      0.5,
      [
        1.0,
        0.162,
        0.0055,
        0.251
      ]
    ],
    [
      0.75,
      [
        1.0,
        0.0614,
        0.0037,
        0.1255
      ]
    ],
    [
      1.0,
      [
        1.0,
        0.0104,
        0.0023,
        0.0
      ]
    ]
  ],
  "texture": {
    "$ogRef": "base/vfx/effekseer-tktk02/textures/Line6"
  },
  "look": {"kind": "emissive"}
});
