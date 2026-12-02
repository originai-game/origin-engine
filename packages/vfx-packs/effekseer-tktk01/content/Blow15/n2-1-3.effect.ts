import { file } from '@origingame/engine/author';
// Effekseer node 2.1.3 "地上リングギザ2"
export default file.effect({
  "main": {
    "texture": {
      "$ogRef": "base/vfx/effekseer-tktk01/textures/Shock_wave_ring0011"
    },
    "channel": "rgba",
    "uv": {
      "tile": [
        4.0,
        1.0
      ]
    }
  },
  "alpha": {
    "kind": "curve",
    "keys": [
      [
        0.0,
        1.0
      ],
      [
        0.625,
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
