import { file } from '@origingame/engine/author';

// Tyre smoke: a pale puff that rises a little and drifts, behind a sliding wheel (src/car.ts).

export default file.particles({
  "colorOverLife": [
    [
      0,
      [
        0.8199999928474426,
        0.800000011920929,
        0.7799999713897705,
        0
      ]
    ],
    [
      0.15000000596046448,
      [
        0.8199999928474426,
        0.800000011920929,
        0.7799999713897705,
        0.800000011920929
      ]
    ],
    [
      1,
      [
        0.8500000238418579,
        0.8399999737739563,
        0.8199999928474426,
        0
      ]
    ]
  ],
  "drag": 1.5,
  "gravity": [
    0,
    0.5,
    0
  ],
  "lifetime": [
    0.800000011920929,
    1.399999976158142
  ],
  "rate": 90,
  "shape": {
    "kind": "sphere",
    "radius": 0.15000000596046448,
    "surface": false
  },
  "size": [
    0.30000001192092896,
    0.6000000238418579
  ],
  "sizeOverLife": [
    [
      0,
      0.5
    ],
    [
      1,
      2.4000000953674316
    ]
  ],
  "softDistance": 0.30000001192092896,
  "speed": [
    0.4000000059604645,
    1.2000000476837158
  ],
  "spread": 60
});
