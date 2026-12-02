import { file } from '@origingame/engine/author';
// Effekseer node 0.7.0.4.2 "Wind"
export default file.effect({
  "main": {
    "texture": {
      "$ogRef": "base/vfx/effekseer-pierre02/textures/Fire_Single"
    },
    "channel": "rgba",
    "uv": {}
  },
  "alpha": {
    "kind": "curve",
    "keys": [
      [
        0.0,
        0.0
      ],
      [
        0.1094,
        0.4246
      ],
      [
        0.2188,
        0.7325
      ],
      [
        0.3281,
        0.9239
      ],
      [
        0.4286,
        1.0
      ],
      [
        0.7344,
        0.4143
      ],
      [
        1.0,
        0.0
      ]
    ]
  },
  "look": {"kind": "emissive", "opacity": 1},
  "doubleSided": true
});
