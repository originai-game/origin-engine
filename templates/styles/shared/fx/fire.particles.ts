import { file, ref } from '@origingame/engine/author';

export default file.particles({
  "bursts": [
    {
      "count": 1,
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
      1,
      [
        1,
        1,
        1,
        1
      ]
    ]
  ],
  "lifetime": [
    1,
    1
  ],
  "maxParticles": 2,
  "shape": {
    "kind": "point"
  },
  "size": [
    200,
    200
  ],
  "sizeOverLife": [
    [
      0,
      1
    ],
    [
      1,
      1
    ]
  ],
  "speed": [
    0,
    0
  ],
  "look": {
    "kind": "emissive"
  },
  "looping": true,
  "rate": 0,
  "duration": 1,
  "sheet": {
    "columns": 4,
    "rows": 4,
    "mode": {
      "kind": "life",
      "cycles": 1
    }
  },
  "texture": ref("@styles/shared/fx/fire-sheet.png")
});
