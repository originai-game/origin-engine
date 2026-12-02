import { file } from '@origingame/engine/author';
// Effekseer node 0.0.0.5.0 "Calve"
export default file.effect({
  "main": {
    "texture": {
      "$ogRef": "base/vfx/effekseer-pierre02/textures/Yakiniku"
    },
    "channel": "rgba",
    "uv": {
      "tile": [
        1.0,
        0.5
      ]
    }
  },
  "look": {"kind": "emissive", "opacity": 1}
});
