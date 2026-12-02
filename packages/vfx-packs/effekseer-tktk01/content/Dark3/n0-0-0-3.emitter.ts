import { file } from '@origingame/engine/author';
// Effekseer node 0.0.0.3 "glow"
export default file.particles({
  "maxParticles": 625,
  "shape": {
    "kind": "box",
    "halfExtents": [
      0.001,
      0.25,
      0.001
    ]
  },
  "spread": 0.0,
  "rate": 6000.0,
  "duration": 0.0833,
  "looping": false,
  "lifetime": [
    0.6667,
    0.6667
  ],
  "speed": [
    0.375,
    1.125
  ],
  "speedOverLife": [
    [
      0.0,
      2.8351
    ],
    [
      0.1875,
      1.8419
    ],
    [
      0.375,
      1.1298
    ],
    [
      0.5469,
      0.7453
    ],
    [
      0.7344,
      0.6186
    ],
    [
      0.7656,
      0.0
    ],
    [
      1.0,
      0.0
    ]
  ],
  "size": [
    2.0,
    2.0
  ],
  "sizeOverLife": [
    [
      0.0,
      0.5
    ],
    [
      0.3438,
      0.588
    ],
    [
      0.5781,
      0.6809
    ],
    [
      0.7969,
      0.8159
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
        0.1166,
        0.0,
        0.0104,
        0.1961
      ]
    ],
    [
      0.5156,
      [
        0.1166,
        0.0,
        0.0494,
        0.095
      ]
    ],
    [
      1.0,
      [
        0.1166,
        0.0,
        0.1166,
        0.0
      ]
    ]
  ],
  "randomColorOverLife": [
    [
      0.0,
      [
        0.3587,
        0.0,
        0.1166,
        0.1961
      ]
    ],
    [
      0.5,
      [
        0.3587,
        0.0,
        0.2195,
        0.098
      ]
    ],
    [
      1.0,
      [
        0.3587,
        0.0,
        0.3587,
        0.0
      ]
    ]
  ],
  "texture": {
    "$ogRef": "base/vfx/effekseer-tktk01/textures/Particle02"
  },
  "look": {"kind": "emissive"}
});
