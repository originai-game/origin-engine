import { file } from '@origingame/engine/author';
// Effekseer node 1.1 "glow"
export default file.particles({
  "maxParticles": 8,
  "shape": {
    "kind": "point"
  },
  "spread": 0.0,
  "rate": 0.0,
  "bursts": [
    {
      "time": 0.0,
      "count": 1,
      "cycles": 8,
      "interval": 0.1
    }
  ],
  "duration": 0.7167,
  "looping": false,
  "lifetime": [
    0.5,
    0.5
  ],
  "speed": [
    0.0,
    0.0
  ],
  "size": [
    12.0,
    12.0
  ],
  "sizeOverLife": [
    [
      0.0,
      0.3333
    ],
    [
      0.0781,
      0.5091
    ],
    [
      0.1719,
      0.6745
    ],
    [
      0.2656,
      0.7966
    ],
    [
      0.375,
      0.893
    ],
    [
      0.4688,
      0.9438
    ],
    [
      0.5781,
      0.975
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
        0.0478,
        0.0104,
        0.0
      ]
    ],
    [
      0.0333,
      [
        1.0,
        0.0513,
        0.0112,
        0.1895
      ]
    ],
    [
      0.5156,
      [
        1.0,
        0.1193,
        0.026,
        0.095
      ]
    ],
    [
      1.0,
      [
        1.0,
        0.2195,
        0.0478,
        0.0
      ]
    ]
  ],
  "texture": {
    "$ogRef": "base/vfx/effekseer-tktk01/textures/Particle02"
  },
  "look": {"kind": "emissive"}
});
