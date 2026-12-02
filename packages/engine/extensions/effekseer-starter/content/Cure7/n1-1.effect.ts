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
        0.20000000298023224,
        1
      ],
      [
        1,
        1
      ]
    ]
  },
  "look": {"kind": "emissive"},
  "doubleSided": true,
  "main": {
    "texture": ref("base/vfx/effekseer-starter/textures/Shock_wave_ring0011"),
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
        1,
        1
      ],
      "rotate": 0
    }
  }
});
