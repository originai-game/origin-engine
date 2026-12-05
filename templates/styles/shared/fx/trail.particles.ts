import { file, ref } from '@origingame/engine/author';

export default file.particles({
  "colorOverLife": [
    [
      0,
      [
        2,
        2,
        2,
        1
      ]
    ],
    [
      0.4,
      [
        1.3,
        1.3,
        1.3,
        0.9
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
  "drag": 2,
  "duration": 1,
  "lifetime": [
    0.3,
    0.6
  ],
  "look": {
    "kind": "emissive"
  },
  "looping": true,
  "maxParticles": 96,
  "rate": 120,
  "shape": {
    "kind": "sphere",
    "radius": 8,
    "surface": false
  },
  "size": [
    12,
    26
  ],
  "sizeOverLife": [
    [
      0,
      1
    ],
    [
      1,
      0.1
    ]
  ],
  "speed": [
    10,
    50
  ],
  "spread": 180,
  "texture": ref("@styles/shared/fx/sparkle.png")
});
