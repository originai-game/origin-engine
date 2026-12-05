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
        1.8,
        1.8,
        1.8,
        0.95
      ]
    ],
    [
      0.5,
      [
        1.2,
        1.2,
        1.2,
        0.6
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
    0.36,
    0.36
  ],
  "maxParticles": 2,
  "shape": {
    "kind": "point"
  },
  "size": [
    210,
    210
  ],
  "sizeOverLife": [
    [
      0,
      0.12
    ],
    [
      0.45,
      0.8
    ],
    [
      1,
      1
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
  "texture": ref("@styles/shared/fx/ring.png")
});
