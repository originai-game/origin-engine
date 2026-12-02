import { file } from '@origingame/engine/author';
// Effekseer node 2 "Node"
export default file.effect({
  "main": {
    "texture": {
      "$ogRef": "base/vfx/effekseer-magicalxspiral/textures/Thunder3"
    },
    "channel": "rgba",
    "uv": {
      "tile": [
        8.0,
        1.0
      ]
    }
  },
  "look": {"kind": "emissive"},
  "doubleSided": true
});
