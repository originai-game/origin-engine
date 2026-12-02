import { file, ref } from '@origingame/engine/author';

export default file.particles({
  "color": [
    0.594,
    0.675,
    0.75,
    1
  ],
  "colorOverLife": [
    [
      0,
      [
        1,
        1,
        1,
        0
      ]
    ],
    [
      0.20000000298023224,
      [
        1,
        1,
        1,
        0.20000000298023224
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
  "drag": 1.5,
  "duration": 2,
  "gravity": [
    0,
    -0.20000000298023224,
    0
  ],
  "lifetime": [
    1.5,
    2.5
  ],
  "maxParticles": 16,
  "rate": 6,
  "rotation": [
    0,
    360
  ],
  "shape": {
    "kind": "sphere",
    "radius": 0.15000000596046448,
    "surface": false
  },
  "sheet": {
    "blend": true,
    "columns": 16,
    "frames": 64,
    "mode": {
      "kind": "life",
      "cycles": 1
    },
    "rows": 4
  },
  "size": [
    0.4000000059604645,
    0.6000000238418579
  ],
  "sizeOverLife": [
    [
      0,
      0.5
    ],
    [
      1,
      2
    ]
  ],
  "softDistance": 0.20000000298023224,
  "speed": [
    0.10000000149011612,
    0.4000000059604645
  ],
  "texture": ref("base/vfx/cinematic-realism/textures/dust"),
  "wind": 1
});
