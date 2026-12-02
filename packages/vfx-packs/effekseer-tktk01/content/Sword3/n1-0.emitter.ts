import { file } from '@origingame/engine/author';
// Effekseer node 1.0 "斬撃２右上"
export default file.particles({
  "maxParticles": 4,
  "shape": {
    "kind": "point"
  },
  "spread": 0.0,
  "rate": 0.0,
  "bursts": [
    {
      "time": 0.0,
      "count": 1,
      "cycles": 3,
      "interval": 0.0167
    }
  ],
  "duration": 0.05,
  "looping": false,
  "lifetime": [
    0.5,
    0.5
  ],
  "speed": [
    11.3137,
    11.3137
  ],
  "speedOverLife": [
    [
      0.0,
      3.6895
    ],
    [
      0.25,
      1.5124
    ],
    [
      0.375,
      0.7867
    ],
    [
      0.5,
      0.3172
    ],
    [
      0.625,
      0.1037
    ],
    [
      0.75,
      0.1464
    ],
    [
      0.875,
      0.4452
    ],
    [
      1.0,
      0.9788
    ]
  ],
  "size": [
    2.0,
    2.0
  ],
  "sizeOverLife": [
    [
      0.0,
      1.0
    ],
    [
      0.0781,
      0.7405
    ],
    [
      0.1562,
      0.5398
    ],
    [
      0.2344,
      0.3903
    ],
    [
      0.3281,
      0.2672
    ],
    [
      0.4688,
      0.1698
    ],
    [
      0.8281,
      0.105
    ],
    [
      1.0,
      0.0
    ]
  ],
  "heightOverLife": [
    [
      0.0,
      2.5
    ],
    [
      0.0781,
      2.8893
    ],
    [
      0.1562,
      3.1902
    ],
    [
      0.2344,
      3.4146
    ],
    [
      0.3281,
      3.5992
    ],
    [
      0.4688,
      3.7453
    ],
    [
      0.8281,
      3.8424
    ],
    [
      1.0,
      4.0
    ]
  ],
  "align": {
    "kind": "upright",
    "axis": [
      0.0,
      -1.0,
      0.0
    ]
  },
  "colorOverLife": [
    [
      0.0,
      [
        0.1801,
        0.0014,
        0.2084,
        0.0
      ]
    ],
    [
      0.1,
      [
        0.1801,
        0.0014,
        0.2084,
        1.0
      ]
    ],
    [
      0.5,
      [
        0.1801,
        0.0014,
        0.2084,
        1.0
      ]
    ],
    [
      1.0,
      [
        0.1801,
        0.0014,
        0.2084,
        0.0
      ]
    ]
  ],
  "rotation": [
    135.0,
    135.0
  ],
  "texture": {
    "$ogRef": "base/vfx/effekseer-tktk01/textures/Line01"
  },
  "look": {"kind": "emissive"}
});
