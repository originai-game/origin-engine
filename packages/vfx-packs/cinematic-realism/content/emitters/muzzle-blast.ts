import { file, ref } from '@origingame/engine/author';

export default file.particles({
  "align": {
    "kind": "velocity",
    "stretch": 0.03999999910593033
  },
  "look": {
    "kind": "emissive"
  },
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
        3,
        2.200000047683716,
        1.2000000476837158,
        1
      ]
    ],
    [
      0.30000001192092896,
      [
        2.4000000953674316,
        1.2000000476837158,
        0.3499999940395355,
        1
      ]
    ],
    [
      1,
      [
        0.6000000238418579,
        0.11999999731779099,
        0.019999999552965164,
        0
      ]
    ]
  ],
  "duration": 0.05000000074505806,
  "gravity": [
    0,
    0,
    0
  ],
  "heightOverLife": [
    [
      0,
      3.200000047683716
    ],
    [
      1,
      1.600000023841858
    ]
  ],
  "lifetime": [
    0.05999999865889549,
    0.10999999940395355
  ],
  "looping": false,
  "maxParticles": 12,
  "rate": 0,
  "shape": {
    "kind": "cone",
    "angleDegrees": 7,
    "radius": 0.029999999329447746
  },
  "size": [
    0.14000000059604645,
    0.23999999463558197
  ],
  "sizeOverLife": [
    [
      0,
      1
    ],
    [
      0.6000000238418579,
      0.800000011920929
    ],
    [
      1,
      0
    ]
  ],
  "speed": [
    9,
    16
  ]
});
