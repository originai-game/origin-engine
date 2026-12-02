import { file, ref } from '@origingame/engine/author';

export default file.particles({
  "align": {
    "kind": "velocity",
    "stretch": 0.02500000037252903
  },
  "look": {
    "kind": "emissive"
  },
  "bursts": [
    {
      "count": 40,
      "cycles": 1,
      "interval": 0,
      "time": 0
    }
  ],
  "colorOverLife": [
    [
      0,
      [
        3,
        3,
        3,
        1
      ]
    ],
    [
      0.5,
      [
        2,
        1.7999999523162842,
        1.399999976158142,
        1
      ]
    ],
    [
      1,
      [
        0.4000000059604645,
        0.30000001192092896,
        0.20000000298023224,
        0
      ]
    ]
  ],
  "drag": 1.7999999523162842,
  "duration": 0.05000000074505806,
  "gravity": [
    0,
    -7,
    0
  ],
  "lifetime": [
    0.20000000298023224,
    0.6000000238418579
  ],
  "looping": false,
  "maxParticles": 44,
  "rate": 0,
  "shape": {
    "kind": "sphere",
    "radius": 0.05000000074505806,
    "surface": false
  },
  "size": [
    0.012000000104308128,
    0.02199999988079071
  ],
  "speed": [
    3,
    9
  ],
  "spread": 180,
  "trail": {
    "head": false,
    "lifetime": 0.05999999865889549,
    "width": 0.3499999940395355
  }
});
