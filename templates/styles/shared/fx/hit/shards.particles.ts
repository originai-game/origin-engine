import { file, ref } from '@origingame/engine/author';

export default file.particles({
  "bursts": [
    {
      "count": 10,
      "cycles": 1,
      "interval": 0,
      "time": 0
    }
  ],
  "colorOverLife": [
    [
      0,
      [
        1.5,
        1.5,
        1.5,
        1
      ]
    ],
    [
      0.75,
      [
        1.1,
        1.1,
        1.1,
        1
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
  "lifetime": [
    0.5,
    0.9
  ],
  "maxParticles": 20,
  "shape": {
    "kind": "sphere",
    "radius": 12,
    "surface": false
  },
  "size": [
    22,
    44
  ],
  "sizeOverLife": [
    [
      0,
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
  "speed": [
    200,
    520
  ],
  "look": {
    "kind": "emissive"
  },
  "looping": false,
  "rate": 0,
  "duration": 0.1,
  "drag": 2,
  "gravity": [
    0,
    -700,
    0
  ],
  "spread": 180,
  "rotation": [
    0,
    360
  ],
  "angularVelocity": [
    -360,
    360
  ],
  "texture": ref("@styles/shared/fx/crystal.png")
});
