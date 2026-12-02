import { file } from '@origingame/engine/author';
// Effekseer node 6.0.0 "Circle Render"
export default file.effect({
  "main": {
    "texture": {
      "$ogRef": "base/vfx/effekseer-andrewfm01/textures/ribbon01_trans"
    },
    "channel": "rgba",
    "uv": {}
  },
  "look": {"kind": "emissive", "opacity": 1},
  "doubleSided": true
});
