import { file } from '@origingame/engine/author';
// Effekseer node 0.5.0.0.5 "消滅柱"
export default file.particles({
  "maxParticles": 5,
  "shape": {
    "kind": "box",
    "halfExtents": [
      5.0,
      1.0,
      0.001
    ]
  },
  "spread": 0.0,
  "rate": 0.0,
  "bursts": [
    {
      "time": 0.0,
      "count": 1,
      "cycles": 6,
      "interval": 0.1167
    }
  ],
  "duration": 0.6,
  "looping": false,
  "lifetime": [
    0.2667,
    0.2667
  ],
  "speed": [
    6.0662,
    13.125
  ],
  "speedOverLife": [
    [
      0.0,
      2.2213
    ],
    [
      0.1875,
      1.3477
    ],
    [
      0.4062,
      0.011
    ],
    [
      0.5469,
      1.067
    ],
    [
      0.6875,
      2.2658
    ],
    [
      0.8281,
      3.6074
    ],
    [
      1.0,
      5.3971
    ]
  ],
  "size": [
    1.0,
    1.0
  ],
  "sizeOverLife": [
    [
      0.0,
      1.0
    ],
    [
      0.0938,
      0.8139
    ],
    [
      0.2031,
      0.6317
    ],
    [
      0.3125,
      0.4826
    ],
    [
      0.4219,
      0.3618
    ],
    [
      0.5312,
      0.2645
    ],
    [
      0.6562,
      0.176
    ],
    [
      1.0,
      0.0
    ]
  ],
  "heightOverLife": [
    [
      0.0,
      1.0
    ],
    [
      0.0938,
      2.6751
    ],
    [
      0.2031,
      4.3147
    ],
    [
      0.3125,
      5.6564
    ],
    [
      0.4219,
      6.7435
    ],
    [
      0.5312,
      7.6191
    ],
    [
      0.6562,
      8.4161
    ],
    [
      1.0,
      10.0
    ]
  ],
  "align": {
    "kind": "upright",
    "axis": [
      0.0,
      -1.0,
      0.0
    ]
  },
  "colorOverLife": [
    [
      0.0,
      [
        1.0,
        1.0,
        1.0,
        1.0
      ]
    ],
    [
      1.0,
      [
        1.0,
        1.0,
        1.0,
        1.0
      ]
    ]
  ],
  "texture": {
    "$ogRef": "base/vfx/effekseer-tktk01/textures/Particle02"
  },
  "look": {"kind": "emissive"},
  "effect": {
    "$ogRef": "base/vfx/effekseer-tktk01/Light4/n0-5-0-0-5.effect"
  }
});
