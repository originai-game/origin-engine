import { file, ref } from '@origingame/engine/author';

export default file.particles({
  "look": {
    "kind": "emissive"
  },
  "colorOverLife": [
    [
      0,
      [3.0, 1.65, 0.24, 0.0]
    ],
    [
      0.20000000298023224,
      [4.0, 2.2, 0.32, 1.0]
    ],
    [
      1,
      [2.0, 1.1, 0.12, 0.0]
    ]
  ],
  "drag": 0.800000011920929,
  "gravity": [
    0,
    1.600000023841858,
    0
  ],
  "lifetime": [
    0.800000011920929,
    1.399999976158142
  ],
  "maxParticles": 128,
  "shape": {
    "kind": "sphere",
    "radius": 0.699999988079071,
    "surface": false
  },
  "size": [
    0.03999999910593033,
    0.09000000357627869
  ],
  "sizeOverLife": [
    [
      0,
      0.4000000059604645
    ],
    [
      0.30000001192092896,
      1
    ],
    [
      1,
      0
    ]
  ],
  "speed": [
    0.20000000298023224,
    0.6000000238418579
  ],
  "spread": 30,
  "texture": ref("base/textures/spark")
});
