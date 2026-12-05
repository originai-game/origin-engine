import { file } from '@origingame/engine/author';
// Effekseer node 0.1.0.1.1.0.2 "FireVariation"
export default file.particles({
  "maxParticles": 105,
  "shape": {
    "kind": "box",
    "halfExtents": [
      0.7594,
      1.2656,
      0.7594
    ]
  },
  "spread": 18.1561,
  "rate": 0.0,
  "bursts": [
    {
      "time": 0.0,
      "count": 42
    }
  ],
  "duration": 0.0167,
  "looping": false,
  "lifetime": [
    0.5167,
    0.6833
  ],
  "speed": [
    38.8039,
    59.4887
  ],
  "speedOverLife": [
    [
      0.0,
      1.3054
    ],
    [
      0.5156,
      0.9741
    ],
    [
      1.0,
      0.7628
    ]
  ],
  "size": [
    8.0156,
    8.0156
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
        0.8751,
        0.7519,
        0.5356,
        0.0
      ]
    ],
    [
      0.1667,
      [
        0.8751,
        0.7519,
        0.5356,
        0.0482
      ]
    ],
    [
      0.2778,
      [
        0.8751,
        0.7519,
        0.5356,
        0.1088
      ]
    ],
    [
      1.0,
      [
        0.8751,
        0.7519,
        0.5356,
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
  "look": {"kind": "emissive"},
  "effect": {
    "$ogRef": "base/vfx/effekseer-pierre02/Benediction/n0-1-0-1-1-0-2.effect"
  }
});
