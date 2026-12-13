import { file, ref } from '@origingame/engine/author';

// MIT Origin Engine (scripts/vfx-toy.ts). Glossy bubbles wobbling up.
export default file.particles({
  "maxParticles": 25,
  "shape": {
    "kind": "sphere",
    "radius": 0.18
  },
  "spread": 20,
  "rate": 10,
  "duration": 1.5,
  "looping": true,
  "lifetime": [
    1,
    1.4
  ],
  "speed": [
    0.65,
    1.1
  ],
  "size": [
    0.075,
    0.19
  ],
  "sizeOverLife": [
    [
      0,
      0.25
    ],
    [
      0.12,
      1
    ],
    [
      0.7,
      0.9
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
    0,
    0
  ],
  "gravity": [
    0,
    0.2,
    0
  ],
  "drag": 1,
  "noise": {
    "strength": 0.4,
    "frequency": 2,
    "scroll": 0.4
  },
  "render": {
    "kind": "mesh",
    "mesh": ref("base/vfx/low-poly/models/puff")
  },
  "look": {
    "kind": "surface",
    "roughness": 0.12
  },
  "colorOverLife": [
    [
      0,
      [
        0.4,
        0.82,
        1,
        0.8
      ]
    ],
    [
      1,
      [
        0.8,
        0.95,
        1,
        0.8
      ]
    ]
  ]
});
