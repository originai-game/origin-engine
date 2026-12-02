import { file } from '@origingame/engine/author';
// Effekseer node 1 "Line1"
export default file.effect({
  "main": {
    "texture": {
      "$ogRef": "base/vfx/effekseer-magicalxspiral/textures/Line1"
    },
    "channel": "rgba",
    "uv": {
      "tile": [
        3.0,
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
