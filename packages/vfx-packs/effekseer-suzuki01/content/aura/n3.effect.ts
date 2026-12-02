import { file } from '@origingame/engine/author';
// Effekseer node 3 "mqoMagma"
export default file.effect({
  "main": {
    "texture": {
      "$ogRef": "base/vfx/effekseer-suzuki01/textures/magma"
    },
    "channel": "rgba",
    "uv": {
      "tile": [
        1.9531,
        1.9531
      ],
      "scroll": [
        0.3516,
        0.7031
      ]
    }
  },
  "look": {"kind": "emissive", "opacity": 1},
  "doubleSided": true
});
