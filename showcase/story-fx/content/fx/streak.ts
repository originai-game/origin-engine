import { file, ref } from '@origingame/engine/author';

export default file.effect({
  "look": {
    "kind": "emissive"
  },
  "color": [4.0, 2.2, 0.32, 1.0],
  "intensity": 1.5,
  "main": {
    "texture": ref("base/textures/noise"),
    "channel": "red",
    "uv": {
      "offset": [
        0,
        0
      ],
      "polar": false,
      "scroll": [
        -2,
        0
      ],
      "tile": [
        3,
        1
      ],
      "rotate": 0
    }
  }
});
