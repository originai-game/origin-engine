import { file, ref } from '@origingame/engine/author';

export default file.particles({
  "align": {
    "kind": "facing",
    "normal": [
      0,
      0.20000000298023224,
      0.9797999858856201
    ]
  },
  "look": {"kind": "emissive", "opacity": 1},
  "bursts": [
    {
      "count": 26,
      "cycles": 2,
      "interval": 0.02500000037252903,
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
        0
      ]
    ],
    [
      0.07810000330209732,
      [
        1,
        1,
        1,
        0.08699999749660492
      ]
    ],
    [
      0.10939999669790268,
      [
        1,
        1,
        1,
        0.1550000011920929
      ]
    ],
    [
      0.1388999968767166,
      [
        1,
        1,
        1,
        0.25099998712539673
      ]
    ],
    [
      0.33329999446868896,
      [
        1,
        1,
        1,
        0.25099998712539673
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
  "duration": 0.04170000180602074,
  "effect": ref("base/vfx/effekseer-starter/FeatherBomb/n0-1-2-4.effect"),
  "lifetime": [
    0.550000011920929,
    0.6499999761581421
  ],
  "looping": false,
  "maxParticles": 65,
  "rate": 0,
  "rotation": [
    -15,
    15
  ],
  "shape": {
    "kind": "box",
    "halfExtents": [
      0.0010000000474974513,
      0.11249999701976776,
      0.5511000156402588
    ]
  },
  "size": [
    6.235400199890137,
    10.39229965209961
  ],
  "sizeOverLife": [
    [
      0,
      0.5774000287055969
    ],
    [
      0.3280999958515167,
      0.6843000054359436
    ],
    [
      1,
      1
    ]
  ],
  "speed": [
    3.4928998947143555,
    8.709099769592285
  ],
  "speedOverLife": [
    [
      0,
      1.541200041770935
    ],
    [
      0.5156000256538391,
      0.9491999745368958
    ],
    [
      1,
      0.5999000072479248
    ]
  ],
  "spread": 26.271900177001953,
  "texture": ref("base/vfx/effekseer-starter/textures/Fire_Blur")
});
