import { file, ref } from '@origingame/engine/author';

export default file.particles({
  "bursts": [
    {
      "count": 5,
      "cycles": 1,
      "interval": 0,
      "time": 0
    }
  ],
  "colorOverLife": [
    [
      0,
      [
        1,
        1,
        1,
        0
      ]
    ],
    [
      0.12,
      [
        1,
        1,
        1,
        0.75
      ]
    ],
    [
      0.6,
      [
        1,
        1,
        1,
        0.45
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
    0.8
  ],
  "maxParticles": 10,
  "shape": {
    "kind": "sphere",
    "radius": 16,
    "surface": false
  },
  "size": [
    60,
    110
  ],
  "sizeOverLife": [
    [
      0,
      0.4
    ],
    [
      0.3,
      1
    ],
    [
      1,
      1.35
    ]
  ],
  "speed": [
    40,
    150
  ],
  "look": {
    "kind": "emissive",
    "opacity": 1
  },
  "looping": false,
  "rate": 0,
  "duration": 0.1,
  "drag": 3,
  "gravity": [
    0,
    50,
    0
  ],
  "spread": 180,
  "rotation": [
    0,
    360
  ],
  "angularVelocity": [
    -30,
    30
  ],
  "texture": ref("@styles/shared/fx/puff.png")
});
