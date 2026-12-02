import { file, ref } from '@origingame/engine/author';

export default file.particles({
  "look": {
    "kind": "emissive"
  },
  "colorOverLife": [
    [
      0,
      [
        2.4000000953674316,
        1.600000023841858,
        0.699999988079071,
        1
      ]
    ],
    [
      0.5,
      [
        1.399999976158142,
        0.5,
        0.10000000149011612,
        1
      ]
    ],
    [
      1,
      [
        0.30000001192092896,
        0.05999999865889549,
        0.009999999776482582,
        0
      ]
    ]
  ],
  "drag": 1,
  "duration": 2,
  "gravity": [
    0,
    -4,
    0
  ],
  "lifetime": [
    0.20000000298023224,
    0.5
  ],
  "maxParticles": 24,
  "rate": 30,
  "shape": {
    "kind": "sphere",
    "radius": 0.029999999329447746,
    "surface": false
  },
  "size": [
    0.009999999776482582,
    0.019999999552965164
  ],
  "speed": [
    0.5,
    2
  ],
  "spread": 180
});
