import { file } from '@origingame/engine/author';
// Effekseer node 0.3.2 "リング着色"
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
  "look": {"kind": "emissive"},
  "doubleSided": true
});
