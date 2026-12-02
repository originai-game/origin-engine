import { file, ref } from '@origingame/engine/author';

export default file.particles({
  "align": {
    "kind": "upright",
    "axis": [
      0,
      1,
      0
    ]
  },
  "look": {"kind": "emissive"},
  "bursts": [
    {
      "count": 9,
      "cycles": 1,
      "interval": 0,
      "time": 0
    }
  ],
  "colorOverLife": [
    [
      0,
      [
        1,
        1,
        1,
        0.25099998712539673
      ]
    ],
    [
      1,
      [
        1,
        1,
        1,
        0.25099998712539673
      ]
    ]
  ],
  "duration": 0.016699999570846558,
  "lifetime": [
    0.41670000553131104,
    0.41670000553131104
  ],
  "looping": false,
  "maxParticles": 23,
  "rate": 0,
  "shape": {
    "kind": "spline",
    "closed": true,
    "points": [
      [
        0,
        0,
        0
      ],
      [
        0,
        0,
        0
      ],
      [
        0,
        0,
        0
      ],
      [
        0,
        0,
        0
      ],
      [
        0,
        0,
        0
      ],
      [
        0,
        0,
        0
      ],
      [
        0,
        0,
        0
      ],
      [
        0,
        0,
        0
      ]
    ]
  },
  "size": [
    0.708299994468689,
    0.708299994468689
  ],
  "speed": [
    0.5313000082969666,
    3.7188000679016113
  ],
  "speedOverLife": [
    [
      0,
      2.6617000102996826
    ],
    [
      0.20309999585151672,
      1.792099952697754
    ],
    [
      0.3905999958515167,
      1.148900032043457
    ],
    [
      0.5781000256538391,
      0.675599992275238
    ],
    [
      0.7811999917030334,
      0.3546000123023987
    ],
    [
      0.7968999743461609,
      0.23829999566078186
    ],
    [
      0.8125,
      0
    ],
    [
      1,
      0
    ]
  ],
  "texture": ref("base/vfx/effekseer-starter/textures/Line01-d5bd32db")
});
