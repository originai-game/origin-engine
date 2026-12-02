import { file } from '@origingame/engine/author';
// Effekseer node 3.0 "Glow"
export default file.particles({
  "maxParticles": 4,
  "shape": {
    "kind": "point"
  },
  "spread": 0.0,
  "rate": 0.0,
  "bursts": [
    {
      "time": 0.0,
      "count": 1
    }
  ],
  "duration": 0.0167,
  "looping": false,
  "lifetime": [
    0.8333,
    0.8333
  ],
  "speed": [
    0.0,
    0.0
  ],
  "size": [
    30.0,
    30.0
  ],
  "sizeOverLife": [
    [
      0.0,
      0.0333
    ],
    [
      0.0781,
      0.2882
    ],
    [
      0.1719,
      0.5281
    ],
    [
      0.2656,
      0.7051
    ],
    [
      0.375,
      0.8449
    ],
    [
      0.4688,
      0.9184
    ],
    [
      0.5781,
      0.9637
    ],
    [
      1.0,
      1.0
    ]
  ],
  "colorOverLife": [
    [
      0.0,
      [
        1.0,
        0.2195,
        0.0478,
        0.0
      ]
    ],
    [
      0.0938,
      [
        1.0,
        0.187,
        0.0407,
        0.2243
      ]
    ],
    [
      0.2,
      [
        1.0,
        0.1535,
        0.0334,
        0.4518
      ]
    ],
    [
      0.6,
      [
        1.0,
        0.0589,
        0.0128,
        0.3514
      ]
    ],
    [
      0.7969,
      [
        1.0,
        0.0296,
        0.0064,
        0.1533
      ]
    ],
    [
      1.0,
      [
        1.0,
        0.0104,
        0.0023,
        0.0
      ]
    ]
  ],
  "texture": {
    "$ogRef": "base/vfx/effekseer-tktk02/textures/Particle02"
  },
  "look": {"kind": "emissive"}
});
