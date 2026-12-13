import { file, ref } from '@origingame/engine/author';

// MIT Origin Engine (scripts/vfx-toy.ts). A boost's flame out of the pipe.
export default file.particles({
  "maxParticles": 32,
  "shape": {
    "kind": "cone",
    "angleDegrees": 6,
    "radius": 0.055
  },
  "spread": 0,
  "rate": 90,
  "duration": 0.9,
  "looping": false,
  "lifetime": [
    0.12,
    0.2
  ],
  "speed": [
    3.5,
    5
  ],
  "size": [
    0.31,
    0.44
  ],
  "sizeOverLife": [
    [
      0,
      0.3
    ],
    [
      0.15,
      1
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
  "drag": 2,
  "inheritVelocity": 0.2,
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
        2.9,
        1.65,
        0.38,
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
