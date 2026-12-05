import { file, ref } from '@origingame/engine/author';

export default file.particles({
  "angularVelocity": [
    -420,
    420
  ],
  "bursts": [
    {
      "count": 12,
      "cycles": 1,
      "interval": 0,
      "time": 0
    }
  ],
  "colorOverLife": [
    [
      0,
      [
        1.5,
        1.5,
        1.5,
        1
      ]
    ],
    [
      0.7,
      [
        1,
        1,
        1,
        1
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
  "drag": 2,
  "gravity": [
    0,
    -900,
    0
  ],
  "lifetime": [
    0.5,
    0.8
  ],
  "maxParticles": 16,
  "rotation": [
    0,
    360
  ],
  "shape": {
    "kind": "sphere",
    "radius": 12,
    "surface": false
  },
  "size": [
    12,
    22
  ],
  "sizeOverLife": [
    [
      0,
      1
    ],
    [
      1,
      0.4
    ]
  ],
  "speed": [
    200,
    460
  ],
  "spread": 180,
  "look": {
    "kind": "emissive"
  },
  "looping": false,
  "rate": 0,
  "duration": 0.1,
  "texture": ref("@styles/shared/fx/shard.png")
});
