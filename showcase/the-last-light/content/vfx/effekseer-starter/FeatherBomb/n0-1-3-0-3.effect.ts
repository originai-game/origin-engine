import { file, ref } from '@origingame/engine/author';

export default file.effect({
  "look": {"kind": "emissive", "opacity": 1},
  "main": {
    "texture": ref("base/vfx/effekseer-starter/textures/Fire_Blur"),
    "channel": "rgba",
    "uv": {
      "offset": [
        0.5,
        0.5
      ],
      "polar": false,
      "scroll": [
        0,
        0
      ],
      "tile": [
        0.5,
        0.5
      ],
      "rotate": 0
    }
  }
});
