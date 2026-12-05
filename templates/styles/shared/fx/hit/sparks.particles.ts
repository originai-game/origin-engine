import { file, ref } from '@origingame/engine/author';

export default file.particles({
  "bursts": [
    {
      "count": 22,
      "cycles": 1,
      "interval": 0,
      "time": 0
    }
  ],
  "colorOverLife": [
    [
      0,
      [
        2.2,
        2.2,
        2.2,
        1
      ]
    ],
    [
      0.5,
      [
        1.4,
        1.4,
        1.4,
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
  "drag": 1.4,
  "gravity": [
    0,
    -1100,
    0
  ],
  "lifetime": [
    0.45,
    0.9
  ],
  "maxParticles": 32,
  "shape": {
    "kind": "sphere",
    "radius": 8,
    "surface": false
  },
  "size": [
    10,
    20
  ],
  "sizeOverLife": [
    [
      0,
      1
    ],
    [
      0.7,
      0.7
    ],
    [
      1,
      0.1
    ]
  ],
  "speed": [
    220,
    620
  ],
  "spread": 180,
  "look": {
    "kind": "emissive"
  },
  "looping": false,
  "rate": 0,
  "duration": 0.1,
  "texture": ref("@styles/shared/fx/glint.png")
});
