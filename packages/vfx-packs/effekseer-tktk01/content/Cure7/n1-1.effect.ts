import { file } from '@origingame/engine/author';
// Effekseer node 1.1 "地面リング"
export default file.effect({
  "main": {
    "texture": {
      "$ogRef": "base/vfx/effekseer-tktk01/textures/Shock_wave_ring0011"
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
        0.2,
        1.0
      ],
      [
        1.0,
        1.0
      ]
    ]
  },
  "look": {"kind": "emissive"},
  "doubleSided": true
});
