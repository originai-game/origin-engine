import { file } from '@origingame/engine/author';
// Effekseer node 0.2.0.0.0.0.0.2.1 "EmberVariation"
export default file.particles({
  "maxParticles": 2400,
  "shape": {
    "kind": "box",
    "halfExtents": [
      0.0717,
      1.6125,
      0.0717
    ]
  },
  "spread": 0.0,
  "rate": 2400.0,
  "duration": 1.0,
  "looping": true,
  "lifetime": [
    0.45,
    1.05
  ],
  "speed": [
    0.215,
    0.645
  ],
  "size": [
    2.15,
    2.15
  ],
  "sizeOverLife": [
    [
      0.0,
      0.1667
    ],
    [
      0.2188,
      0.4059
    ],
    [
      0.4531,
      0.6207
    ],
    [
      0.7031,
      0.8114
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
      0.0,
      1.0
    ]
  },
  "colorOverLife": [
    [
      0.0,
      [
        0.2195,
        0.0055,
        0.0104,
        0.0
      ]
    ],
    [
      0.1333,
      [
        0.2195,
        0.0055,
        0.0104,
        0.502
      ]
    ],
    [
      0.5333,
      [
        0.2195,
        0.0055,
        0.0104,
        0.502
      ]
    ],
    [
      1.0,
      [
        0.2195,
        0.0055,
        0.0104,
        0.0
      ]
    ]
  ],
  "rotation": [
    -360.0,
    360.0
  ],
  "angularVelocity": [
    -180.0,
    180.0
  ],
  "texture": {
    "$ogRef": "base/vfx/effekseer-pierre02/textures/Splash"
  },
  "look": {"kind": "emissive", "opacity": 1},
  "effect": {
    "$ogRef": "base/vfx/effekseer-pierre02/BloodLance/n0-2-0-0-0-0-0-2-1.effect"
  }
});
