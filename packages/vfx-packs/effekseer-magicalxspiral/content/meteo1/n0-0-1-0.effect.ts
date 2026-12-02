import { file } from '@origingame/engine/author';
// Effekseer node 0.0.1.0 "Node"
export default file.effect({
  "main": {
    "texture": {
      "$ogRef": "base/vfx/effekseer-magicalxspiral/textures/ShockWave5"
    },
    "channel": "rgba",
    "uv": {
      "scroll": [
        0.0,
        0.9375
      ]
    }
  },
  "look": {"kind": "emissive"},
  "doubleSided": true
});
