import { file, ref } from '@origingame/engine/author';

export default file.particles({
  "bursts": [
    {
      "count": 30,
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
        1
      ]
    ],
    [
      0.5,
      [
        1,
        1,
        1,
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
  "drag": 0.4000000059604645,
  "duration": 1.600000023841858,
  "gravity": [
    0,
    30,
    0
  ],
  "lifetime": [
    0.8999999761581421,
    1.2000000476837158
  ],
  "look": {
    "kind": "emissive"
  },
  "looping": false,
  "maxParticles": 96,
  "rate": 22,
  "round": true,
  "shape": {
    "kind": "sphere",
    "radius": 150,
    "surface": true
  },
  "size": [
    12,
    22
  ],
  "sizeOverLife": [
    [
      0,
      1
    ],
    [
      1,
      0.20000000298023224
    ]
  ],
  "speed": [
    40,
    110
  ],
  "spread": 28,
  "texture": ref("@styles/shared/fx/sparkle.png")
});
