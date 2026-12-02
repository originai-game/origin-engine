import { file } from '@origingame/engine/author';
// Effekseer node 0.1.0 "粒子"
export default file.particles({
  "maxParticles": 125,
  "shape": {
    "kind": "spline",
    "closed": true,
    "points": [
      [
        0.0,
        0.0,
        -0.75
      ],
      [
        -0.5303,
        0.0,
        -0.5303
      ],
      [
        -0.75,
        0.0,
        0.0
      ],
      [
        -0.5303,
        0.0,
        0.5303
      ],
      [
        0.0,
        0.0,
        0.75
      ],
      [
        0.5303,
        0.0,
        0.5303
      ],
      [
        0.75,
        0.0,
        0.0
      ],
      [
        0.5303,
        0.0,
        -0.5303
      ]
    ]
  },
  "spread": 0.0,
  "rate": 2400.0,
  "duration": 0.0417,
  "looping": false,
  "lifetime": [
    0.3333,
    0.6667
  ],
  "speed": [
    4.0,
    16.0
  ],
  "speedOverLife": [
    [
      0.0,
      2.1324
    ],
    [
      0.2656,
      1.4047
    ],
    [
      0.5,
      0.8969
    ],
    [
      0.75,
      0.5051
    ],
    [
      1.0,
      0.2705
    ]
  ],
  "size": [
    0.25,
    0.25
  ],
  "sizeOverLife": [
    [
      0.0,
      1.0
    ],
    [
      0.0938,
      0.8139
    ],
    [
      0.2031,
      0.6317
    ],
    [
      0.3125,
      0.4826
    ],
    [
      0.4219,
      0.3618
    ],
    [
      0.5312,
      0.2645
    ],
    [
      0.6562,
      0.176
    ],
    [
      1.0,
      0.0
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
      0.0333,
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
        0.502
      ]
    ]
  ],
  "texture": {
    "$ogRef": "base/vfx/effekseer-tktk01/textures/Particle01"
  },
  "look": {"kind": "emissive"}
});
