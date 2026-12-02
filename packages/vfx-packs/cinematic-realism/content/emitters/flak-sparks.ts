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
      "count": 36,
      "cycles": 1,
      "interval": 0,
      "time": 0
    }
  ],
  "colorOverLife": [
    [
      0,
      [
        2,
        1.2000000476837158,
        0.44999998807907104,
        1
      ]
    ],
    [
      0.5,
      [
        1.2000000476837158,
        0.4000000059604645,
        0.07999999821186066,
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
  "drag": 1.600000023841858,
  "duration": 0.05000000074505806,
  "gravity": [
    0,
    -6,
    0
  ],
  "lifetime": [
    0.30000001192092896,
    0.8999999761581421
  ],
  "looping": false,
  "maxParticles": 40,
  "rate": 0,
  "shape": {
    "kind": "sphere",
    "radius": 0.20000000298023224,
    "surface": false
  },
  "size": [
    0.014000000432133675,
    0.026000000536441803
  ],
  "speed": [
    4,
    10
  ],
  "spread": 180,
  "trail": {
    "head": false,
    "lifetime": 0.07999999821186066,
    "width": 0.3499999940395355
  }
});
