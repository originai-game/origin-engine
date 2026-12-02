import { file } from '@origingame/engine/author';
// Effekseer node 0.2.0 "衝撃リングギザギザ"
export default file.effect({
  "main": {
    "texture": {
      "$ogRef": "base/vfx/effekseer-tktk01/textures/Shock_wave_ring0011"
    },
    "channel": "rgba",
    "uv": {
      "tile": [
        2.0,
        1.0
      ]
    }
  },
  "look": {"kind": "emissive"},
  "doubleSided": true
});
