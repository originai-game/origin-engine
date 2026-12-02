import { file } from '@origingame/engine/author';
// Effekseer node 0.5.0.2 "FireVariation"
export default file.particles({
  "maxParticles": 65,
  "shape": {
    "kind": "box",
    "halfExtents": [
      2.2744,
      2.7617,
      0.001
    ]
  },
  "spread": 32.2691,
  "rate": 0.0,
  "bursts": [
    {
      "time": 0.0,
      "count": 13,
      "cycles": 4,
      "interval": 0.0333
    }
  ],
  "duration": 0.1167,
  "looping": false,
  "lifetime": [
    0.4167,
    0.5833
  ],
  "speed": [
    8.3053,
    15.1302
  ],
  "speedOverLife": [
    [
      0.0,
      0.8435
    ],
    [
      1.0,
      1.1071
    ]
  ],
  "size": [
    8.0,
    8.0
  ],
  "sizeOverLife": [
    [
      0.0,
      0.8
    ],
    [
      1.0,
      1.0
    ]
  ],
  "heightOverLife": [
    [
      0.0,
      0.25
    ],
    [
      1.0,
      1.25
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
      0.1875,
      [
        1.0,
        1.0,
        1.0,
        0.1414
      ]
    ],
    [
      0.2656,
      [
        1.0,
        1.0,
        1.0,
        0.2329
      ]
    ],
    [
      0.3333,
      [
        1.0,
        1.0,
        1.0,
        0.3346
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
  "rotation": [
    -6.0,
    6.0
  ],
  "texture": {
    "$ogRef": "base/vfx/effekseer-pierre02/textures/Fire_Blur"
  },
  "look": {"kind": "emissive", "opacity": 1},
  "effect": {
    "$ogRef": "base/vfx/effekseer-pierre02/Sword_Storm/n0-5-0-2.effect"
  }
});
