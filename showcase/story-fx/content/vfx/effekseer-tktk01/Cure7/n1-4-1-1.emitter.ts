import { file } from '@origingame/engine/author';
// Effekseer node 1.4.1.1 "星反転"
export default file.particles({
  "maxParticles": 32,
  "shape": {
    "kind": "box",
    "halfExtents": [
      0.001,
      0.25,
      0.001
    ]
  },
  "spread": 180.0,
  "rate": 240.0,
  "duration": 0.1042,
  "looping": false,
  "lifetime": [
    0.5,
    0.8333
  ],
  "speed": [
    0.375,
    2.625
  ],
  "speedOverLife": [
    [
      0.0,
      2.1308
    ],
    [
      0.25,
      1.3814
    ],
    [
      0.5,
      0.8473
    ],
    [
      0.75,
      0.5423
    ],
    [
      1.0,
      0.4657
    ]
  ],
  "size": [
    0.5,
    0.75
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
        0.1961
      ]
    ],
    [
      0.25,
      [
        1.0,
        1.0,
        1.0,
        0.3922
      ]
    ],
    [
      0.5,
      [
        1.0,
        1.0,
        1.0,
        0.1961
      ]
    ],
    [
      1.0,
      [
        1.0,
        1.0,
        1.0,
        0.1961
      ]
    ]
  ],
  "rotation": [
    45.0,
    45.0
  ],
  "angularVelocity": [
    -540.0,
    -270.0
  ],
  "texture": {
    "$ogRef": "base/vfx/effekseer-tktk01/textures/star"
  },
  "look": {"kind": "emissive"}
});
