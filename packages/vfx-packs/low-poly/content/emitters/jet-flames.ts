import { file, ref } from '@origingame/engine/author';

// MIT Origin Engine (scripts/vfx-toy.ts). A toy jet's flame cone.
export default file.particles({
  "maxParticles": 42,
  "shape": {
    "kind": "cone",
    "angleDegrees": 3,
    "radius": 0.058
  },
  "spread": 0,
  "rate": 110,
  "duration": 1,
  "looping": true,
  "lifetime": [
    0.14,
    0.22
  ],
  "speed": [
    3.5,
    4.4
  ],
  "size": [
    0.32,
    0.41
  ],
  "sizeOverLife": [
    [
      0,
      1
    ],
    [
      0.52,
      0.76
    ],
    [
      1,
      0
    ]
  ],
  "rotation": [
    -8,
    8
  ],
  "align": {
    "kind": "velocity",
    "stretch": 0
  },
  "angularVelocity": [
    -10,
    10
  ],
  "gravity": [
    0,
    0,
    0
  ],
  "drag": 2.5,
  "render": {
    "kind": "mesh",
    "mesh": ref("base/vfx/low-poly/models/flame")
  },
  "look": {
    "kind": "emissive",
    "opacity": 1
  },
  "colorOverLife": [
    [
      0,
      [
        2.5,
        1.85,
        0.52,
        1
      ]
    ],
    [
      1,
      [
        1.21,
        0.077,
        0.043,
        1
      ]
    ]
  ]
});
