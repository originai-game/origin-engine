import { file } from '@origingame/engine/author';
// Effekseer node 0.1.1.0 "Feather"
export default file.effect({
  "main": {
    "texture": {
      "$ogRef": "base/vfx/effekseer-pierre02/textures/Feather"
    },
    "channel": "rgba",
    "uv": {
      "tile": [
        0.25,
        0.25
      ],
      "offset": [
        0.5,
        0.75
      ]
    }
  },
  "look": {"kind": "emissive", "opacity": 1}
});
