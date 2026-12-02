import { file } from '@origingame/engine/author';
// Effekseer node 0.0.0.0.0 "火の尻尾"
export default file.effect({
  "main": {
    "texture": {
      "$ogRef": "base/vfx/effekseer-tktk01/textures/Flame01"
    },
    "channel": "rgba",
    "uv": {}
  },
  "look": {"kind": "emissive"},
  "doubleSided": true
});
