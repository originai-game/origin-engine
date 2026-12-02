import { file } from '@origingame/engine/author';
// Effekseer node 0.7.0.1.0.0.1.7.0 "Smoke_Variation1"
export default file.effect({
  "main": {
    "texture": {
      "$ogRef": "base/vfx/effekseer-pierre02/textures/Smoke"
    },
    "channel": "rgba",
    "uv": {
      "tile": [
        0.5,
        0.5
      ]
    }
  },
  "look": {"kind": "emissive", "opacity": 1}
});
