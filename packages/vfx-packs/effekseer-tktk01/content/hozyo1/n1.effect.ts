import { file } from '@origingame/engine/author';
// Effekseer node 1 "地面グロー"
export default file.effect({
  "main": {
    "texture": {
      "$ogRef": "base/vfx/effekseer-tktk01/textures/Particle02"
    },
    "channel": "rgba",
    "uv": {}
  },
  "look": {"kind": "emissive"},
  "doubleSided": true
});
