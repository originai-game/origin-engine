import { file } from '@origingame/engine/author';
// Effekseer node 0.3.0.1 "火の粉余韻"
export default file.particles({
  "maxParticles": 1250,
  "shape": {
    "kind": "spline",
    "closed": true,
    "points": [
      [
        0.0,
        0.0,
        0.0
      ],
      [
        0.0,
        0.0,
        0.0
      ],
      [
        0.0,
        0.0,
        0.0
      ],
      [
        0.0,
        0.0,
        0.0
      ],
      [
        0.0,
        0.0,
        0.0
      ],
      [
        0.0,
        0.0,
        0.0
      ],
      [
        0.0,
        0.0,
        0.0
      ],
      [
        0.0,
        0.0,
        0.0
      ]
    ]
  },
  "spread": 0.0,
  "rate": 0.0,
  "bursts": [
    {
      "time": 0.0,
      "count": 1000
    }
  ],
  "duration": 0.0167,
  "looping": false,
  "lifetime": [
    0.1667,
    0.8333
  ],
  "speed": [
    8.0,
    16.0
  ],
  "speedOverLife": [
    [
      0.0,
      2.1308
    ],
    [
      0.25,
      1.3814
    ],
    [
      0.5,
      0.8473
    ],
    [
      0.75,
      0.5423
    ],
    [
      1.0,
      0.4657
    ]
  ],
  "size": [
    3.0,
    3.0
  ],
  "sizeOverLife": [
    [
      0.0,
      0.3333
    ],
    [
      1.0,
      1.0
    ]
  ],
  "align": {
    "kind": "facing",
    "normal": [
      0.0,
      -1.0,
      0.0
    ]
  },
  "colorOverLife": [
    [
      0.0,
      [
        1.0,
        0.0023,
        0.0104,
        0.1961
      ]
    ],
    [
      0.2031,
      [
        1.0,
        0.0116,
        0.0038,
        0.1239
      ]
    ],
    [
      0.4219,
      [
        1.0,
        0.0238,
        0.0011,
        0.0709
      ]
    ],
    [
      1.0,
      [
        1.0,
        0.0478,
        0.0,
        0.0
      ]
    ]
  ],
  "randomColorOverLife": [
    [
      0.0,
      [
        1.0,
        0.0254,
        0.1166,
        0.1961
      ]
    ],
    [
      0.1562,
      [
        1.0,
        0.0611,
        0.0541,
        0.1383
      ]
    ],
    [
      0.3438,
      [
        1.0,
        0.1071,
        0.0197,
        0.0873
      ]
    ],
    [
      0.6094,
      [
        1.0,
        0.1619,
        0.0036,
        0.0405
      ]
    ],
    [
      1.0,
      [
        1.0,
        0.2195,
        0.0,
        0.0
      ]
    ]
  ],
  "rotation": [
    -180.0,
    180.0
  ],
  "texture": {
    "$ogRef": "base/vfx/effekseer-tktk01/textures/Fog3002"
  },
  "look": {"kind": "emissive"}
});
