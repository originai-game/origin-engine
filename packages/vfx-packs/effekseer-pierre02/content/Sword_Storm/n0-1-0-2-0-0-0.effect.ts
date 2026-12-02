import { file } from '@origingame/engine/author';
// Effekseer node 0.1.0.2.0.0.0 "WindTracker"
export default file.effect({
  "main": {
    "texture": {
      "$ogRef": "base/vfx/effekseer-pierre02/textures/Line_2"
    },
    "channel": "rgba",
    "uv": {
      "tile": [
        0.5,
        2.0
      ]
    }
  },
  "look": {"kind": "emissive"},
  "doubleSided": true
});
