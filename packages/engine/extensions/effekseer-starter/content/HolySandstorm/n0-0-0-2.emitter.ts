import { file, ref } from '@origingame/engine/author';

export default file.particles({
  "align": {
    "kind": "facing",
    "normal": [
      0,
      1,
      0
    ]
  },
  "look": {"kind": "emissive", "opacity": 1},
  "bursts": [
    {
      "count": 2,
      "cycles": 240,
      "interval": 0.016699999570846558,
      "time": 0
    }
  ],
  "colorOverLife": [
    [
      0,
      [
        0.5356000065803528,
        0.4422999918460846,
        0.21950000524520874,
        0
      ]
    ],
    [
      0.058800000697374344,
      [
        0.5356000065803528,
        0.4422999918460846,
        0.21950000524520874,
        1
      ]
    ],
    [
      0.17649999260902405,
      [
        0.5356000065803528,
        0.4422999918460846,
        0.21950000524520874,
        1
      ]
    ],
    [
      1,
      [
        0.5356000065803528,
        0.4422999918460846,
        0.21950000524520874,
        0
      ]
    ]
  ],
  "duration": 4,
  "gravity": [
    13.976200103759766,
    0,
    52.15999984741211
  ],
  "lifetime": [
    1.333299994468689,
    1.5
  ],
  "looping": false,
  "maxParticles": 215,
  "rate": 0,
  "shape": {
    "kind": "box",
    "halfExtents": [
      1.2000000476837158,
      1.2000000476837158,
      1.2000000476837158
    ]
  },
  "size": [
    27.5,
    27.5
  ],
  "sizeOverLife": [
    [
      0,
      0.07270000129938126
    ],
    [
      1,
      1
    ]
  ],
  "speed": [
    0.6000000238418579,
    1.7999999523162842
  ],
  "texture": ref("base/vfx/effekseer-starter/textures/Wind")
});
