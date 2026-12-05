import { file, ref } from '@origingame/engine/author';

export default file.particles({
  "look": {
    "kind": "emissive"
  },
  "colorOverLife": [
    [
      0,
      [
        0,
        0,
        0,
        0
      ]
    ],
    [
      0.20000000298023224,
      [
        0.6000000238418579,
        1.2999999523162842,
        2.799999952316284,
        1
      ]
    ],
    [
      1,
      [
        0.10000000149011612,
        0.30000001192092896,
        1,
        0
      ]
    ]
  ],
  "duration": 2,
  "gravity": [
    0,
    0.800000011920929,
    0
  ],
  "lifetime": [
    0.800000011920929,
    1.399999976158142
  ],
  "maxParticles": 48,
  "noise": {
    "frequency": 1,
    "scroll": 0.30000001192092896,
    "strength": 0.15000000596046448
  },
  "rate": 20,
  "shape": {
    "kind": "sphere",
    "radius": 1,
    "surface": true
  },
  "size": [
    0.012000000104308128,
    0.024000000208616257
  ],
  "speed": [
    0,
    0
  ]
});
