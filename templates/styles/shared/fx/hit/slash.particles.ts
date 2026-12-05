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
        1.5,
        1.5,
        1.5,
        1
      ]
    ],
    [
      0.45,
      [
        1.2,
        1.2,
        1.2,
        0.9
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
    0.26,
    0.26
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
      0.55
    ],
    [
      0.3,
      1
    ],
    [
      1,
      1.08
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
    150,
    210
  ],
  "angularVelocity": [
    -160,
    -90
  ],
  "texture": ref("@styles/shared/fx/slash.png")
});
