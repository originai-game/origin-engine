import { file } from '@origingame/engine/author';
// Effekseer node 0 "Outer Ring"
export default file.effect({
  "main": {
    "texture": {
      "$ogRef": "base/vfx/effekseer-andrewfm01/textures/ribbon01_trans"
    },
    "channel": "rgba",
    "uv": {
      "tile": [
        7.619,
        1.0
      ]
    }
  },
  "look": {"kind": "emissive", "opacity": 1},
  "doubleSided": true
});
