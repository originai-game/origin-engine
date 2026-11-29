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
        1,
        1,
        1,
        1
      ]
    ],
    [
      0.4,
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
  "duration": 0.10000000149011612,
  "gravity": [
    0,
    -900,
    0
  ],
  "heightOverLife": [
    [
      0,
      1
    ],
    [
      0.14000000059604645,
      0.20000000298023224
    ],
    [
      0.2800000011920929,
      1
    ],
    [
      0.41999998688697815,
      0.20000000298023224
    ],
    [
      0.5600000023841858,
      1
    ],
    [
      0.699999988079071,
      0.20000000298023224
    ],
    [
      0.8399999737739563,
      1
    ],
    [
      1,
      0.20000000298023224
    ]
  ],
  "lifetime": [
    0.65,
    0.85
  ],
  "looping": false,
  "maxParticles": 40,
  "rate": 0,
  "rotation": [
    -20,
    20
  ],
  "shape": {
    "kind": "cone",
    "angleDegrees": 30,
    "radius": 4
  },
  "size": [
    18,
    26
  ],
  "speed": [
    300,
    360
  ],
  "sizeOverLife": [[0, 0.65], [0.25, 1], [0.55, 0.8], [1, 0]],
  "texture": ref("@styles/shared/fx/coin.png")
});
