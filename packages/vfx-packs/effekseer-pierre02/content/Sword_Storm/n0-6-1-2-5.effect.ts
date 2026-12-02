import { file } from '@origingame/engine/author';
// Effekseer node 0.6.1.2.5 "Fire_Variation1"
export default file.effect({
  "main": {
    "texture": {
      "$ogRef": "base/vfx/effekseer-pierre02/textures/Fire"
    },
    "channel": "rgba",
    "uv": {
      "tile": [
        0.5,
        0.5
      ],
      "offset": [
        0.5,
        0.0
      ]
    }
  },
  "look": {"kind": "emissive"}
});
