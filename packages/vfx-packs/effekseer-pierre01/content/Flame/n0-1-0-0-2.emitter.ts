import { file } from '@origingame/engine/author';
// Effekseer node 0.1.0.0.2 "FireVariation"
export default file.particles({
  "maxParticles": 40,
  "shape": {
    "kind": "box",
    "halfExtents": [
      0.001,
      0.8115,
      0.5843
    ]
  },
  "spread": 26.0675,
  "rate": 300.0,
  "duration": 0.1067,
  "looping": false,
  "lifetime": [
    0.2,
    0.3
  ],
  "speed": [
    5.1,
    13.4466
  ],
  "speedOverLife": [
    [
      0.0,
      1.3481
    ],
    [
      1.0,
      0.7036
    ]
  ],
  "size": [
    5.1962,
    8.6603
  ],
  "sizeOverLife": [
    [
      0.0,
      0.5774
    ],
    [
      0.3281,
      0.6843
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
      0.8115,
      0.5843
    ]
  },
  "colorOverLife": [
    [
      0.0,
      [
        1.0,
        0.3587,
        0.1166,
        0.0
      ]
    ],
    [
      0.1094,
      [
        1.0,
        0.3587,
        0.1166,
        0.1043
      ]
    ],
    [
      0.1875,
      [
        1.0,
        0.3587,
        0.1166,
        0.2175
      ]
    ],
    [
      0.2656,
      [
        1.0,
        0.3587,
        0.1166,
        0.3964
      ]
    ],
    [
      0.2969,
      [
        1.0,
        0.3587,
        0.1166,
        0.493
      ]
    ],
    [
      0.3333,
      [
        1.0,
        0.3587,
        0.1166,
        0.6275
      ]
    ],
    [
      1.0,
      [
        1.0,
        0.3587,
        0.1166,
        0.0
      ]
    ]
  ],
  "rotation": [
    -9.0,
    9.0
  ],
  "texture": {
    "$ogRef": "base/vfx/effekseer-pierre01/textures/Fire_Blur"
  },
  "look": {"kind": "emissive"},
  "effect": {
    "$ogRef": "base/vfx/effekseer-pierre01/Flame/n0-1-0-0-2.effect"
  }
});
