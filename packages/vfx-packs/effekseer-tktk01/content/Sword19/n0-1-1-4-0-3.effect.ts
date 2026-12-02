import { file } from '@origingame/engine/author';
// Effekseer node 0.1.1.4.0.3 "軌跡glow"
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
