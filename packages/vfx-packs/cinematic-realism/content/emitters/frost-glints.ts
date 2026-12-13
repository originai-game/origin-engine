import { file, ref } from '@origingame/engine/author';

export default file.particles({
  "look": {
    "kind": "emissive"
  },
  "colorOverLife": [
    [
      0,
      [
        0,
        0,
        0,
        0
      ]
    ],
    [
      0.30000001192092896,
      [
        1.600000023841858,
        2,
        2.5999999046325684,
        1
      ]
    ],
    [
      1,
      [
        0,
        0,
        0,
        0
      ]
    ]
  ],
  "duration": 2,
  "gravity": [
    0,
    -0.65,
    0
  ],
  "lifetime": [
    0.36,
    0.74
  ],
  "maxParticles": 40,
  "rate": 32,
  "shape": {
    "kind": "box",
    "halfExtents": [
      0.43,
      0.800000011920929,
      0.36
    ]
  },
  "size": [
    0.026,
    0.059
  ],
  "sizeOverLife": [
    [0, 0.25],
    [0.26, 1.2],
    [0.55, 0.72],
    [1, 0]
  ],
  "space": "local",
  "speed": [
    0,
    0
  ]
});
