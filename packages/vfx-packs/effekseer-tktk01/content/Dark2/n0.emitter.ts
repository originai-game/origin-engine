import { file } from '@origingame/engine/author';
// Effekseer node 0 "魔法陣"
export default file.particles({
  "maxParticles": 7,
  "shape": {
    "kind": "point"
  },
  "spread": 0.0,
  "rate": 0.0,
  "bursts": [
    {
      "time": 0.0,
      "count": 1,
      "cycles": 5,
      "interval": 0.05
    }
  ],
  "duration": 0.2167,
  "looping": false,
  "lifetime": [
    1.5,
    1.5
  ],
  "speed": [
    0.0,
    0.0
  ],
  "size": [
    4.0,
    4.0
  ],
  "sizeOverLife": [
    [
      0.0,
      0.25
    ],
    [
      0.4375,
      0.9883
    ],
    [
      0.4531,
      1.0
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
      0.0,
      1.0
    ]
  },
  "colorOverLife": [
    [
      0.0,
      [
        0.4368,
        0.0415,
        1.0,
        1.0
      ]
    ],
    [
      0.2031,
      [
        0.3933,
        0.0398,
        0.9491,
        0.8913
      ]
    ],
    [
      0.4444,
      [
        0.3075,
        0.0364,
        0.844,
        0.656
      ]
    ],
    [
      0.4844,
      [
        0.2921,
        0.0358,
        0.8242,
        0.4608
      ]
    ],
    [
      0.5312,
      [
        0.274,
        0.035,
        0.8006,
        0.2908
      ]
    ],
    [
      0.6406,
      [
        0.2329,
        0.0331,
        0.7452,
        0.0773
      ]
    ],
    [
      0.75,
      [
        0.1951,
        0.0313,
        0.6915,
        0.0131
      ]
    ],
    [
      1.0,
      [
        0.1275,
        0.0278,
        0.586,
        0.0
      ]
    ]
  ],
  "angularVelocity": [
    300.0,
    300.0
  ],
  "texture": {
    "$ogRef": "base/vfx/effekseer-tktk01/textures/circle4"
  },
  "look": {"kind": "emissive"}
});
