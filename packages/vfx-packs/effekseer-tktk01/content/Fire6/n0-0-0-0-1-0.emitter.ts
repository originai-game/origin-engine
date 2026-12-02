import { file } from '@origingame/engine/author';
// Effekseer node 0.0.0.0.1.0 "Node"
export default file.particles({
  "maxParticles": 377,
  "shape": {
    "kind": "point"
  },
  "spread": 0.0,
  "rate": 600.0,
  "duration": 0.5833,
  "looping": false,
  "lifetime": [
    0.5,
    0.5
  ],
  "speed": [
    6.075,
    6.075
  ],
  "speedOverLife": [
    [
      0.0,
      1.5
    ],
    [
      0.6562,
      1.5
    ],
    [
      0.6719,
      0.25
    ],
    [
      0.6875,
      0.0
    ],
    [
      1.0,
      0.0
    ]
  ],
  "size": [
    6.75,
    6.75
  ],
  "sizeOverLife": [
    [
      0.0,
      0.2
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
        0.8355,
        0.0564,
        0.043,
        0.098
      ]
    ],
    [
      0.5,
      [
        0.7893,
        0.1801,
        0.0486,
        0.049
      ]
    ],
    [
      0.75,
      [
        0.7667,
        0.2716,
        0.0515,
        0.0245
      ]
    ],
    [
      1.0,
      [
        0.7445,
        0.3838,
        0.0546,
        0.0
      ]
    ]
  ],
  "texture": {
    "$ogRef": "base/vfx/effekseer-tktk01/textures/Particle02"
  },
  "look": {"kind": "emissive"}
});
