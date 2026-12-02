import { file } from '@origingame/engine/author';
// Effekseer node 0.0.7.1 "LineColor"
export default file.particles({
  "maxParticles": 13,
  "shape": {
    "kind": "spline",
    "closed": true,
    "points": [
      [
        0.0,
        3.0,
        0.0
      ],
      [
        -2.1213,
        2.1213,
        0.0
      ],
      [
        -3.0,
        0.0,
        0.0
      ],
      [
        -2.1213,
        -2.1213,
        0.0
      ],
      [
        0.0,
        -3.0,
        0.0
      ],
      [
        2.1213,
        -2.1213,
        0.0
      ],
      [
        3.0,
        0.0,
        0.0
      ],
      [
        2.1213,
        2.1213,
        0.0
      ]
    ]
  },
  "spread": 0.0,
  "rate": 0.0,
  "bursts": [
    {
      "time": 0.0,
      "count": 1,
      "cycles": 10,
      "interval": 0.0667
    }
  ],
  "duration": 0.6167,
  "looping": false,
  "lifetime": [
    1.6667,
    1.6667
  ],
  "speed": [
    0.0,
    0.0
  ],
  "size": [
    2.5,
    2.5
  ],
  "heightOverLife": [
    [
      0.0,
      0.625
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
        1.0,
        0.0478,
        0.0104,
        0.0
      ]
    ],
    [
      0.05,
      [
        1.0,
        0.0478,
        0.0104,
        1.0
      ]
    ],
    [
      1.0,
      [
        1.0,
        0.0478,
        0.0104,
        1.0
      ]
    ]
  ],
  "randomColorOverLife": [
    [
      0.0,
      [
        1.0,
        0.5356,
        0.1166,
        0.0
      ]
    ],
    [
      0.05,
      [
        1.0,
        0.5356,
        0.1166,
        1.0
      ]
    ],
    [
      1.0,
      [
        1.0,
        0.5356,
        0.1166,
        1.0
      ]
    ]
  ],
  "texture": {
    "$ogRef": "base/vfx/effekseer-tktk02/textures/Line01"
  },
  "look": {"kind": "emissive"}
});
