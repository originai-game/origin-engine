import { file } from '@origingame/engine/author';
// Effekseer node 1.0.0.0.0.1.0 "LineGlow"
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
    0.3333,
    0.3333
  ],
  "speed": [
    0.474,
    0.474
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
    3.7917,
    3.7917
  ],
  "heightOverLife": [
    [
      0.0,
      0.4167
    ],
    [
      0.4531,
      0.4742
    ],
    [
      1.0,
      0.5
    ]
  ],
  "colorOverLife": [
    [
      0.0,
      [
        0.2195,
        0.0478,
        1.0,
        0.0
      ]
    ],
    [
      0.05,
      [
        0.2076,
        0.0452,
        0.973,
        0.251
      ]
    ],
    [
      0.5,
      [
        0.1166,
        0.0254,
        0.7482,
        0.251
      ]
    ],
    [
      0.95,
      [
        0.0532,
        0.0116,
        0.5552,
        0.251
      ]
    ],
    [
      1.0,
      [
        0.0478,
        0.0104,
        0.5356,
        0.0
      ]
    ]
  ],
  "randomColorOverLife": [
    [
      0.0,
      [
        0.5356,
        0.2195,
        1.0,
        0.0
      ]
    ],
    [
      0.05,
      [
        0.5162,
        0.2076,
        0.9862,
        0.251
      ]
    ],
    [
      0.5,
      [
        0.3587,
        0.1166,
        0.8671,
        0.251
      ]
    ],
    [
      0.95,
      [
        0.2318,
        0.0532,
        0.7563,
        0.251
      ]
    ],
    [
      1.0,
      [
        0.2195,
        0.0478,
        0.7445,
        0.0
      ]
    ]
  ],
  "texture": {
    "$ogRef": "base/vfx/effekseer-tktk02/textures/Line01"
  },
  "look": {"kind": "emissive"}
});
