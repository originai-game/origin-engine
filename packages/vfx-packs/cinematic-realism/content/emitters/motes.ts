import { file, ref } from '@origingame/engine/author';

export default file.particles({
  "look": {
    "kind": "emissive"
  },
  "bursts": [
    {
      "count": 18,
      "cycles": 1,
      "interval": 0,
      "time": 0
    }
  ],
  "colorOverLife": [
    [
      0,
      [
        1.2000000476837158,
        0.699999988079071,
        0.18000000715255737,
        0.4000000059604645
      ]
    ],
    [
      0.11999999731779099,
      [
        2.5999999046325684,
        1.5,
        0.3499999940395355,
        1
      ]
    ],
    [
      0.550000011920929,
      [
        1.7999999523162842,
        0.8999999761581421,
        0.20000000298023224,
        1
      ]
    ],
    [
      1,
      [
        0.5,
        0.25,
        0.07999999821186066,
        0
      ]
    ]
  ],
  "drag": 1,
  "duration": 0.05000000074505806,
  "gravity": [
    0,
    0.5,
    0
  ],
  "lifetime": [
    0.6000000238418579,
    1.100000023841858
  ],
  "looping": false,
  "maxParticles": 20,
  "noise": {
    "frequency": 2,
    "scroll": 0.30000001192092896,
    "strength": 0.15000000596046448
  },
  "rate": 0,
  "shape": {
    "kind": "sphere",
    "radius": 0.25,
    "surface": false
  },
  "size": [
    0.03500000014901161,
    0.06499999761581421
  ],
  "speed": [
    0.25,
    0.6499999761581421
  ],
  "spread": 180
});
