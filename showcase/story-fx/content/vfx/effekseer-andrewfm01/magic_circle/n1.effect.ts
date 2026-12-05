import { file } from '@origingame/engine/author';
// Effekseer node 1 "Outer Ring 2"
export default file.effect({
  "main": {
    "texture": {
      "$ogRef": "base/vfx/effekseer-andrewfm01/textures/ribbon01_trans"
    },
    "channel": "rgba",
    "uv": {
      "tile": [
        3.0,
        1.0
      ]
    }
  },
  "look": {"kind": "emissive"},
  "doubleSided": true
});
