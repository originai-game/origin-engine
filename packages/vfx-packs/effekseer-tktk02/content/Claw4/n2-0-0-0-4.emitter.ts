import { file } from '@origingame/engine/author';
// Effekseer node 2.0.0.0.4 "Distortion"
export default file.particles({
  "maxParticles": 7,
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
      "count": 1,
      "cycles": 5,
      "interval": 0.0167
    }
  ],
  "duration": 0.0833,
  "looping": false,
  "lifetime": [
    0.75,
    0.75
  ],
  "speed": [
    0.0,
    0.0
  ],
  "size": [
    26.25,
    26.25
  ],
  "sizeOverLife": [
    [
      0.0,
      0.0571
    ],
    [
      0.0781,
      0.3057
    ],
    [
      0.1719,
      0.5397
    ],
    [
      0.2656,
      0.7124
    ],
    [
      0.375,
      0.8487
    ],
    [
      0.4688,
      0.9205
    ],
    [
      0.5781,
      0.9646
    ],
    [
      1.0,
      1.0
    ]
  ],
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
      0.2222,
      [
        1.0,
        1.0,
        1.0,
        0.502
      ]
    ],
    [
      0.7778,
      [
        1.0,
        1.0,
        1.0,
        0.502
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
    "$ogRef": "base/vfx/effekseer-tktk02/textures/Distortion6"
  },
  "look": {"kind": "distortion", "strength": 0.004}
});
