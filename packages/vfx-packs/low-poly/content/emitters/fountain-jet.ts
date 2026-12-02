import { file, ref } from '@origingame/engine/author';

// MIT Origin Engine (scripts/vfx-toy.ts). A toy fountain's jet of drops.
export default file.particles({
  "maxParticles": 70,
  "shape": {
    "kind": "cone",
    "angleDegrees": 5,
    "radius": 0.03
  },
  "rate": 46,
  "duration": 1,
  "looping": true,
  "lifetime": [
    0.75,
    0.9
  ],
  "speed": [
    3.6,
    4.2
  ],
  "size": [
    0.06,
    0.1
  ],
  "sizeOverLife": [
    [
      0,
      1
    ],
    [
      0.8,
      1
    ],
    [
      1,
      0
    ]
  ],
  "rotation": [
    0,
    360
  ],
  "angularVelocity": [
    -60,
    60
  ],
  "gravity": [
    0,
    -9.8,
    0
  ],
  "drag": 0.4,
  "render": {
    "kind": "mesh",
    "mesh": ref("base/vfx/low-poly/models/drop")
  },
  "look": {
    "kind": "surface",
    "roughness": 0.12
  },
  "colorOverLife": [
    [
      0,
      [
        0.068,
        0.392,
        0.871,
        1
      ]
    ],
    [
      1,
      [
        0.068,
        0.392,
        0.871,
        1
      ]
    ]
  ]
});
