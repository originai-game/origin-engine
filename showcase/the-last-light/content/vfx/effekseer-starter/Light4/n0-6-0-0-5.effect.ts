import { file, ref } from '@origingame/engine/author';

export default file.effect({
  "look": {"kind": "emissive"},
  "main": {
    "texture": ref("base/vfx/effekseer-starter/textures/Particle02-b223f51c"),
    "channel": "rgba",
    "uv": {
      "offset": [
        0,
        0
      ],
      "polar": false,
      "scroll": [
        0,
        0
      ],
      "tile": [
        1,
        0.5
      ],
      "rotate": 0
    }
  }
});
