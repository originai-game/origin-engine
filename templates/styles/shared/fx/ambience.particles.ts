import { file, ref } from '@origingame/engine/author';

export default file.particles({
  "colorOverLife": [
    [
      0,
      [
        1,
        1,
        1,
        0
      ]
    ],
    [
      0.25,
      [
        1,
        1,
        1,
        0.8
      ]
    ],
    [
      0.75,
      [
        1,
        1,
        1,
        0.6
      ]
    ],
    [
      1,
      [
        1,
        1,
        1,
        0
      ]
    ]
  ],
  "gravity": [
    0,
    3,
    0
  ],
  "lifetime": [
    7,
    11
  ],
  "look": {
    "kind": "emissive"
  },
  "maxParticles": 64,
  "rate": 5,
  "shape": {
    "kind": "box",
    "halfExtents": [
      1,
      1,
      0
    ]
  },
  "size": [
    10,
    26
  ],
  "sizeOverLife": [
    [
      0,
      0.6
    ],
    [
      0.5,
      1
    ],
    [
      1,
      0.6
    ]
  ],
  "speed": [
    4,
    14
  ],
  "spread": 180,
  "texture": ref("@styles/shared/fx/glint.png")
});
