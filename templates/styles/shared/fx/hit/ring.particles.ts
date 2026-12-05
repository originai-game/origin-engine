import { file, ref } from '@origingame/engine/author';

export default file.particles({
  "bursts": [
    {
      "count": 1,
      "cycles": 1,
      "interval": 0,
      "time": 0
    }
  ],
  "colorOverLife": [
    [
      0,
      [
        1.3,
        1.3,
        1.3,
        0.95
      ]
    ],
    [
      0.5,
      [
        1.1,
        1.1,
        1.1,
        0.7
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
    0.38,
    0.38
  ],
  "maxParticles": 2,
  "shape": {
    "kind": "point"
  },
  "size": [
    200,
    200
  ],
  "sizeOverLife": [
    [
      0,
      0.2
    ],
    [
      0.35,
      0.8
    ],
    [
      1,
      1.15
    ]
  ],
  "speed": [
    0,
    0
  ],
  "look": {
    "kind": "emissive"
  },
  "looping": false,
  "rate": 0,
  "duration": 0.1,
  "rotation": [
    0,
    360
  ],
  "texture": ref("@styles/shared/fx/shock.png")
});
