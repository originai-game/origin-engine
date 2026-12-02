import { file } from '@origingame/engine/author';
// Effekseer node 1.1.2 "軌跡glow"
export default file.effect({
  "main": {
    "texture": {
      "$ogRef": "base/vfx/effekseer-tktk01/textures/Line01"
    },
    "channel": "rgba",
    "uv": {}
  },
  "look": {"kind": "emissive"},
  "doubleSided": true
});
