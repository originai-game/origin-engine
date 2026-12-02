import { file } from '@origingame/engine/author';
// Effekseer node 1.1 "Distortion"
export default file.particles({
  "maxParticles": 13,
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
      "count": 10
    }
  ],
  "duration": 0.0167,
  "looping": false,
  "lifetime": [
    0.5,
    0.5
  ],
  "speed": [
    0.0,
    0.0
  ],
  "size": [
    15.0,
    15.0
  ],
  "sizeOverLife": [
    [
      0.0,
      0.1333
    ],
    [
      0.0781,
      0.3618
    ],
    [
      0.1719,
      0.5769
    ],
    [
      0.2656,
      0.7356
    ],
    [
      0.375,
      0.8609
    ],
    [
      0.4688,
      0.9269
    ],
    [
      0.5781,
      0.9675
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
      0.1667,
      [
        1.0,
        1.0,
        1.0,
        0.3333
      ]
    ],
    [
      0.25,
      [
        1.0,
        1.0,
        1.0,
        0.45
      ]
    ],
    [
      0.3281,
      [
        1.0,
        1.0,
        1.0,
        0.5291
      ]
    ],
    [
      0.4062,
      [
        1.0,
        1.0,
        1.0,
        0.5789
      ]
    ],
    [
      0.5,
      [
        1.0,
        1.0,
        1.0,
        0.6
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
  "look": {"kind": "distortion", "strength": 0.02}
});
