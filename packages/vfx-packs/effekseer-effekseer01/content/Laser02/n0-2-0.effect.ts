import { file } from '@origingame/engine/author';
// Effekseer node 0.2.0 "Laser"
export default file.effect({
  "main": {
    "texture": {
      "$ogRef": "base/vfx/effekseer-effekseer01/textures/LaserMain02"
    },
    "channel": "rgba",
    "uv": {}
  },
  "look": {"kind": "emissive"},
  "doubleSided": true
});
