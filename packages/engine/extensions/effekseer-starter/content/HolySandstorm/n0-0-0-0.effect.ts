import { file, ref } from '@origingame/engine/author';

export default file.effect({
  "look": {"kind": "emissive"},
  "main": {
    "texture": ref("base/vfx/effekseer-starter/textures/Smoke-037c8d34"),
    "channel": "rgba",
    "uv": {
      "offset": [
        0,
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
