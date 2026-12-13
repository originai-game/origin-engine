import { file, ref } from '@origingame/engine/author';

export default file.particles({
  "look": {
    "kind": "emissive",
    "opacity": 1
  },
  "color": [
    2.4,
    0.56,
    0.12,
    1
  ],
  "duration": 2,
  "gravity": [
    0,
    0,
    0
  ],
  "lifetime": [
    0.32,
    0.46
  ],
  "maxParticles": 24,
  "rate": 48,
  "render": {
    "kind": "mesh",
    "mesh": "tetrahedron"
  },
  "shape": {
    "kind": "point"
  },
  "size": [
    0.12,
    0.16
  ],
  "sizeOverLife": [
    [0, 1],
    [
      0.3,
      0.85
    ],
    [
      1,
      0
    ]
  ],
  "speed": [
    0.20000000298023224,
    0.20000000298023224
  ]
});
