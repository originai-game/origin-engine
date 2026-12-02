import { file } from '@origingame/engine/author';
// Effekseer node 1 "グロー画像"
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
      "count": 1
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
      1.0
    ],
    [
      0.0781,
      0.7388
    ],
    [
      0.1719,
      0.4988
    ],
    [
      0.2656,
      0.3275
    ],
    [
      0.3594,
      0.2129
    ],
    [
      0.5156,
      0.1153
    ],
    [
      0.8594,
      0.0631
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
        0.9828,
        0.9828,
        0.9828,
        0.9922
      ]
    ],
    [
      0.0781,
      [
        0.9325,
        0.7072,
        0.3342,
        0.9614
      ]
    ],
    [
      0.1719,
      [
        0.8739,
        0.4404,
        0.0146,
        0.9244
      ]
    ],
    [
      0.2969,
      [
        0.7991,
        0.1884,
        0.0,
        0.8752
      ]
    ],
    [
      0.4375,
      [
        0.7193,
        0.0377,
        0.0,
        0.8197
      ]
    ],
    [
      0.6719,
      [
        0.5861,
        0.0066,
        0.0,
        0.7219
      ]
    ],
    [
      0.8281,
      [
        0.2701,
        0.0002,
        0.0,
        0.4974
      ]
    ],
    [
      1.0,
      [
        0.0684,
        0.0,
        0.0,
        0.2504
      ]
    ]
  ],
  "rotation": [
    -180.0,
    180.0
  ],
  "texture": {
    "$ogRef": "base/vfx/effekseer-tktk01/textures/Particle02"
  },
  "look": {"kind": "emissive"}
});
