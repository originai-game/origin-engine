import { file, ref } from '@origingame/engine/author';

export default file.effect({
  "alpha": {
    "kind": "curve",
    "keys": [
      [
        0,
        0
      ],
      [
        0.125,
        1
      ],
      [
        0.9375,
        1
      ],
      [
        1,
        0
      ]
    ]
  },
  "look": {"kind": "emissive"},
  "doubleSided": true,
  "main": {
    "texture": ref("base/vfx/effekseer-starter/textures/ShockWave1"),
    "channel": "rgba",
    "uv": {
      "offset": [
        0,
        0
      ],
      "polar": false,
      "scroll": [
        0,
        0
      ],
      "tile": [
        6,
        1
      ],
      "rotate": 0
    }
  }
});
