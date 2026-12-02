import { file, ref } from '@origingame/engine/author';

export default file.particles({
  "align": {
    "kind": "velocity",
    "stretch": 0.05000000074505806
  },
  "bursts": [
    {
      "count": 96,
      "cycles": 1,
      "interval": 0,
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
        1
      ]
    ],
    [
      0.6000000238418579,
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
  "drag": 1.3,
  "duration": 0.10000000149011612,
  "lifetime": [
    0.8,
    1.4
  ],
  "look": {
    "kind": "emissive"
  },
  "looping": false,
  "maxParticles": 128,
  "rate": 0,
  "shape": {
    "kind": "sphere",
    "radius": 4,
    "surface": false
  },
  "size": [
    8,
    14
  ],
  "sizeOverLife": [
    [
      0,
      1
    ],
    [
      1,
      0.20000000298023224
    ]
  ],
  "speed": [
    170,
    510
  ],
  "spread": 180,
  "texture": ref("@styles/shared/fx/glint.png")
});
