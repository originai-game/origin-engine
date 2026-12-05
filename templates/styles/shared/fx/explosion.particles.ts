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
      0.85,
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
  "lifetime": [
    0.7,
    0.7
  ],
  "maxParticles": 2,
  "shape": {
    "kind": "point"
  },
  "size": [
    320,
    320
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
  "looping": false,
  "rate": 0,
  "duration": 0.1,
  "sheet": {
    "columns": 4,
    "rows": 4,
    "mode": {
      "kind": "life",
      "cycles": 1
    }
  },
  "texture": ref("@styles/shared/fx/explosion-sheet.png")
});
