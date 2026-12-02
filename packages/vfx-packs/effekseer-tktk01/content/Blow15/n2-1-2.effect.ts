import { file } from '@origingame/engine/author';
// Effekseer node 2.1.2 "リング模様"
export default file.effect({
  "main": {
    "texture": {
      "$ogRef": "base/vfx/effekseer-tktk01/textures/FractalNoise_2"
    },
    "channel": "rgba",
    "uv": {
      "tile": [
        2.0,
        2.0
      ]
    }
  },
  "look": {"kind": "emissive"},
  "doubleSided": true
});
