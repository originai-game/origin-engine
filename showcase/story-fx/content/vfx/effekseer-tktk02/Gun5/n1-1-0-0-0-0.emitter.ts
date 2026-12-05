import { file } from '@origingame/engine/author';
// Effekseer node 1.1.0.0.0.0 "Ware"
export default file.particles({
  "maxParticles": 125,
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
  "duration": 0.0833,
  "looping": false,
  "lifetime": [
    0.6667,
    0.6667
  ],
  "speed": [
    1.9,
    6.9
  ],
  "speedOverLife": [
    [
      0.0,
      3.1196
    ],
    [
      0.1875,
      2.0694
    ],
    [
      0.3438,
      1.3532
    ],
    [
      0.5469,
      0.6663
    ],
    [
      0.7344,
      0.2774
    ],
    [
      0.75,
      0.0536
    ],
    [
      0.7656,
      0.1541
    ],
    [
      1.0,
      0.1644
    ]
  ],
  "size": [
    0.375,
    0.625
  ],
  "sizeOverLife": [
    [
      0.0,
      1.0
    ],
    [
      0.1094,
      0.7835
    ],
    [
      0.2188,
      0.6011
    ],
    [
      0.3281,
      0.4494
    ],
    [
      0.4531,
      0.3096
    ],
    [
      0.5781,
      0.2009
    ],
    [
      0.7031,
      0.1185
    ],
    [
      1.0,
      0.0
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
        1.0,
        1.0,
        1.0,
        0.0
      ]
    ],
    [
      0.125,
      [
        1.0,
        1.0,
        1.0,
        0.7529
      ]
    ],
    [
      0.25,
      [
        1.0,
        1.0,
        1.0,
        1.0
      ]
    ],
    [
      0.75,
      [
        1.0,
        1.0,
        1.0,
        1.0
      ]
    ],
    [
      1.0,
      [
        1.0,
        1.0,
        1.0,
        0.0
      ]
    ]
  ],
  "texture": {
    "$ogRef": "base/vfx/effekseer-tktk02/textures/shield1"
  },
  "look": {"kind": "emissive"}
});
