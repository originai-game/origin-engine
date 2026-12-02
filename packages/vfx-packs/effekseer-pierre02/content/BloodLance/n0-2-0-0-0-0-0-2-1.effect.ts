import { file } from '@origingame/engine/author';
// Effekseer node 0.2.0.0.0.0.0.2.1 "EmberVariation"
export default file.effect({
  "main": {
    "texture": {
      "$ogRef": "base/vfx/effekseer-pierre02/textures/Splash"
    },
    "channel": "rgba",
    "uv": {
      "tile": [
        0.5,
        0.5
      ],
      "offset": [
        0.0,
        0.5
      ]
    }
  },
  "look": {"kind": "emissive", "opacity": 1}
});
