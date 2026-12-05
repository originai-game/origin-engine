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
      0.4,
      [
        1.2,
        1.2,
        1.2,
        0.8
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
    0.2,
    0.2
  ],
  "maxParticles": 2,
  "shape": {
    "kind": "point"
  },
  "size": [
    150,
    150
  ],
  "sizeOverLife": [
    [
      0,
      0.3
    ],
    [
      0.25,
      1
    ],
    [
      1,
      1.2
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
  "texture": ref("@styles/shared/fx/impact.png")
});
