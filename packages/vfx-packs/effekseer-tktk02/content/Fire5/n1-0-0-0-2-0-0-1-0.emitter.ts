import { file } from '@origingame/engine/author';
// Effekseer node 1.0.0.0.2.0.0.1.0 "particleColor"
export default file.particles({
  "maxParticles": 188,
  "shape": {
    "kind": "box",
    "halfExtents": [
      0.001,
      0.1,
      0.001
    ]
  },
  "spread": 0.0,
  "rate": 600.0,
  "duration": 0.25,
  "looping": false,
  "lifetime": [
    1.0,
    1.0
  ],
  "speed": [
    1.4679,
    2.7964
  ],
  "speedOverLife": [
    [
      0.0,
      5.8021
    ],
    [
      0.1875,
      2.2912
    ],
    [
      0.2812,
      1.1208
    ],
    [
      0.375,
      0.3714
    ],
    [
      0.4844,
      0.029
    ],
    [
      0.6562,
      0.2173
    ],
    [
      0.6875,
      0.0
    ],
    [
      1.0,
      0.0
    ]
  ],
  "size": [
    0.875,
    1.125
  ],
  "colorOverLife": [
    [
      0.0,
      [
        1.0,
        0.0478,
        0.0104,
        0.0
      ]
    ],
    [
      0.1667,
      [
        1.0,
        0.0395,
        0.0086,
        0.251
      ]
    ],
    [
      0.6667,
      [
        1.0,
        0.0196,
        0.0043,
        0.251
      ]
    ],
    [
      1.0,
      [
        1.0,
        0.0104,
        0.0023,
        0.0
      ]
    ]
  ],
  "randomColorOverLife": [
    [
      0.0,
      [
        1.0,
        0.2195,
        0.0478,
        0.0
      ]
    ],
    [
      0.1667,
      [
        1.0,
        0.1813,
        0.0395,
        0.251
      ]
    ],
    [
      0.6667,
      [
        1.0,
        0.09,
        0.0196,
        0.251
      ]
    ],
    [
      1.0,
      [
        1.0,
        0.0478,
        0.0104,
        0.0
      ]
    ]
  ],
  "texture": {
    "$ogRef": "base/vfx/effekseer-tktk02/textures/Particle02"
  },
  "look": {"kind": "emissive"}
});
