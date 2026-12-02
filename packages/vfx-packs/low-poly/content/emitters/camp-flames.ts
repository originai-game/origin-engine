import { file, ref } from '@origingame/engine/author';

// MIT Origin Engine (scripts/vfx-toy.ts). Flame pieces licking up from a campfire.
export default file.particles({
  "maxParticles": 43,
  "shape": {
    "kind": "sphere",
    "radius": 0.12
  },
  "spread": 15,
  "rate": 36,
  "duration": 1,
  "looping": true,
  "lifetime": [
    0.45,
    0.7
  ],
  "speed": [
    0.3,
    0.7
  ],
  "size": [
    0.3,
    0.46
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
  "angularVelocity": [
    -10,
    10
  ],
  "gravity": [
    0,
    1,
    0
  ],
  "drag": 1.5,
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
        1.35,
        0.87,
        0.057,
        1
      ]
    ],
    [
      1,
      [
        1.089,
        0.069,
        0.038,
        1
      ]
    ]
  ]
});
