import { file } from '@origingame/engine/author';
// Effekseer node 0.0.0.2 "CosmosSmoke_Green"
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
      ],
      "offset": [
        0.5,
        0.5
      ]
    }
  },
  "look": {"kind": "emissive", "opacity": 1}
});
