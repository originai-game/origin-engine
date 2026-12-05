import { file, ref } from '@origingame/engine/author';

export default file.particles({
  "bursts": [
    {
      "count": 18,
      "cycles": 1,
      "interval": 0,
      "time": 0
    }
  ],
  "colorOverLife": [
    [
      0,
      [
        2.4,
        2.4,
        2.4,
        1
      ]
    ],
    [
      0.7,
      [
        1.5,
        1.5,
        1.5,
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
    0.45,
    0.9
  ],
  "maxParticles": 36,
  "shape": {
    "kind": "sphere",
    "radius": 8,
    "surface": false
  },
  "size": [
    14,
    30
  ],
  "sizeOverLife": [
    [
      0,
      1
    ],
    [
      0.6,
      0.7
    ],
    [
      1,
      0
    ]
  ],
  "speed": [
    180,
    520
  ],
  "look": {
    "kind": "emissive"
  },
  "looping": false,
  "rate": 0,
  "duration": 0.1,
  "drag": 1.4,
  "gravity": [
    0,
    -620,
    0
  ],
  "spread": 180,
  "rotation": [
    0,
    90
  ],
  "angularVelocity": [
    -180,
    180
  ],
  "texture": ref("@styles/shared/fx/star.png")
});
