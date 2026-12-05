import { file } from '@origingame/engine/author';
// Effekseer node 0.0.3.8.1 "Smoke_Variation2"
export default file.effect({
  "main": {
    "texture": {
      "$ogRef": "base/vfx/effekseer-pierre01/textures/Smoke"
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
  "look": {"kind": "emissive", "opacity": 1}
});
