import { file, ref } from '@origingame/engine/author';

export default file.particles({
  "look": {"kind": "emissive"},
  "colorOverLife": [
    [
      0,
      [
        0.4097999930381775,
        1,
        1,
        0
      ]
    ],
    [
      0.25,
      [
        0.4097999930381775,
        1,
        1,
        0
      ]
    ],
    [
      0.75,
      [
        0.4097999930381775,
        1,
        1,
        0
      ]
    ],
    [
      1,
      [
        0.4097999930381775,
        1,
        1,
        0
      ]
    ]
  ],
  "duration": 0.06669999659061432,
  "lifetime": [
    3.3333001136779785,
    3.3333001136779785
  ],
  "looping": false,
  "maxParticles": 500,
  "randomColorOverLife": [
    [
      0,
      [
        0.666100025177002,
        1,
        1,
        0
      ]
    ],
    [
      0.25,
      [
        0.666100025177002,
        1,
        1,
        0.49799999594688416
      ]
    ],
    [
      0.75,
      [
        0.666100025177002,
        1,
        1,
        0.49799999594688416
      ]
    ],
    [
      1,
      [
        0.666100025177002,
        1,
        1,
        0
      ]
    ]
  ],
  "rate": 6000,
  "shape": {
    "kind": "sphere",
    "radius": 6,
    "surface": false
  },
  "size": [
    0.10000000149011612,
    0.4000000059604645
  ],
  "speed": [
    0.021199999377131462,
    0.08489999920129776
  ],
  "spread": 180,
  "texture": ref("base/vfx/effekseer-starter/textures/Particle01")
});
