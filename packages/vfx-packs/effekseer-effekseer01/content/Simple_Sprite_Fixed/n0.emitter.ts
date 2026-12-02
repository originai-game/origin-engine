import { file } from '@origingame/engine/author';
// Effekseer node 0 "Node"
export default file.particles({
  "maxParticles": 32,
  "shape": {
    "kind": "point"
  },
  "spread": 0.0,
  "rate": 0.0,
  "bursts": [
    {
      "time": 0.0,
      "count": 1,
      "cycles": 25,
      "interval": 0.0333
    }
  ],
  "duration": 0.8167,
  "looping": false,
  "lifetime": [
    0.8333,
    0.8333
  ],
  "speed": [
    12.0,
    12.0
  ],
  "size": [
    18.75,
    18.75
  ],
  "sizeOverLife": [
    [
      0.0,
      0.0533
    ],
    [
      0.125,
      0.0988
    ],
    [
      0.25,
      0.165
    ],
    [
      0.375,
      0.2521
    ],
    [
      0.5,
      0.36
    ],
    [
      0.75,
      0.6383
    ],
    [
      0.875,
      0.8087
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
      1.0,
      0.0
    ]
  },
  "colorOverLife": [
    [
      0.0,
      [
        0.5356,
        0.5356,
        0.5356,
        1.0
      ]
    ],
    [
      0.2344,
      [
        0.2977,
        0.2977,
        0.2977,
        0.7656
      ]
    ],
    [
      0.3594,
      [
        0.2011,
        0.2011,
        0.2011,
        0.6406
      ]
    ],
    [
      0.4844,
      [
        0.1247,
        0.1247,
        0.1247,
        0.5156
      ]
    ],
    [
      0.7344,
      [
        0.029,
        0.029,
        0.029,
        0.2656
      ]
    ],
    [
      1.0,
      [
        0.0,
        0.0,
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
    "$ogRef": "base/vfx/effekseer-effekseer01/textures/Particle03"
  },
  "look": {"kind": "emissive"}
});
