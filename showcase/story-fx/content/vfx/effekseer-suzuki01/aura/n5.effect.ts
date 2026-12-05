import { file } from '@origingame/engine/author';
// Effekseer node 5 "mqoCloud"
export default file.effect({
  "main": {
    "texture": {
      "$ogRef": "base/vfx/effekseer-suzuki01/textures/aura3_type2"
    },
    "channel": "rgba",
    "uv": {
      "tile": [
        1.9531,
        1.9531
      ],
      "scroll": [
        0.1172,
        -0.2344
      ]
    }
  },
  "look": {"kind": "emissive"},
  "doubleSided": true
});
