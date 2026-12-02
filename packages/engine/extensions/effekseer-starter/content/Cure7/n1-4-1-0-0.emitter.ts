import { file, ref } from '@origingame/engine/author';

export default file.particles({
  "look": {"kind": "emissive"},
  "colorOverLife": [
    [
      0,
      [
        1,
        1,
        0.31119999289512634,
        0
      ]
    ],
    [
      0.25,
      [
        1,
        1,
        0.4368000030517578,
        0.19609999656677246
      ]
    ],
    [
      0.5,
      [
        1,
        1,
        0.5860000252723694,
        0
      ]
    ],
    [
      1,
      [
        1,
        1,
        0.5860000252723694,
        0
      ]
    ]
  ],
  "duration": 0.10419999808073044,
  "lifetime": [
    0.666700005531311,
    0.666700005531311
  ],
  "looping": false,
  "maxParticles": 32,
  "rate": 240,
  "shape": {
    "kind": "box",
    "halfExtents": [
      0.0010000000474974513,
      0.25,
      0.0010000000474974513
    ]
  },
  "size": [
    0.7811999917030334,
    0.7811999917030334
  ],
  "sizeOverLife": [
    [
      0,
      0
    ],
    [
      0.25,
      1
    ],
    [
      0.5,
      0
    ],
    [
      1,
      0
    ]
  ],
  "speed": [
    0,
    1.875
  ],
  "speedOverLife": [
    [
      0,
      2.1308000087738037
    ],
    [
      0.25,
      1.3813999891281128
    ],
    [
      0.5,
      0.8472999930381775
    ],
    [
      0.75,
      0.5422999858856201
    ],
    [
      1,
      0.4657000005245209
    ]
  ],
  "texture": ref("base/vfx/effekseer-starter/textures/Particle02-b223f51c")
});
