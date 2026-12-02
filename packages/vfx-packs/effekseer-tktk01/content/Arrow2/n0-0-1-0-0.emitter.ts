import { file } from '@origingame/engine/author';
// Effekseer node 0.0.1.0.0 "glow"
export default file.particles({
  "maxParticles": 63,
  "shape": {
    "kind": "box",
    "halfExtents": [
      0.001,
      0.125,
      0.001
    ]
  },
  "spread": 0.0,
  "rate": 0.0,
  "bursts": [
    {
      "time": 0.0,
      "count": 50
    }
  ],
  "duration": 0.0167,
  "looping": false,
  "lifetime": [
    1.6667,
    1.6667
  ],
  "speed": [
    0.125,
    1.375
  ],
  "speedOverLife": [
    [
      0.0,
      13.6983
    ],
    [
      0.0625,
      6.6769
    ],
    [
      0.0938,
      4.4521
    ],
    [
      0.125,
      3.2877
    ],
    [
      0.1406,
      3.1032
    ],
    [
      0.1562,
      0.3104
    ],
    [
      0.1719,
      0.0
    ],
    [
      1.0,
      0.0
    ]
  ],
  "size": [
    0.125,
    0.125
  ],
  "colorOverLife": [
    [
      0.0,
      [
        1.0,
        1.0,
        0.0,
        0.7059
      ]
    ],
    [
      1.0,
      [
        1.0,
        1.0,
        0.0,
        0.7059
      ]
    ]
  ],
  "texture": {
    "$ogRef": "base/vfx/effekseer-tktk01/textures/Particle02"
  },
  "look": {"kind": "emissive"}
});
