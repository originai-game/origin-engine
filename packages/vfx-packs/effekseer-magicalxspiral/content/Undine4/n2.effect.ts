import { file } from '@origingame/engine/author';
// Effekseer node 2 "Line1"
export default file.effect({
  "main": {
    "texture": {
      "$ogRef": "base/vfx/effekseer-magicalxspiral/textures/ShockWave1"
    },
    "channel": "rgba",
    "uv": {
      "tile": [
        6.0,
        1.0
      ]
    }
  },
  "alpha": {
    "kind": "curve",
    "keys": [
      [
        0.0,
        0.0
      ],
      [
        0.125,
        1.0
      ],
      [
        0.9375,
        1.0
      ],
      [
        1.0,
        0.0
      ]
    ]
  },
  "look": {"kind": "emissive"},
  "doubleSided": true
});
