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
        2.4,
        2.4,
        2.4,
        1
      ]
    ],
    [
      0.35,
      [
        1.6,
        1.6,
        1.6,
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
    0.22,
    0.22
  ],
  "maxParticles": 2,
  "shape": {
    "kind": "point"
  },
  "size": [
    190,
    190
  ],
  "sizeOverLife": [
    [
      0,
      0.35
    ],
    [
      0.3,
      1
    ],
    [
      1,
      1.25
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
  "texture": ref("@styles/shared/fx/glint.png")
});
