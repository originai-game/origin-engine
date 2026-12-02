import { file, ref } from '@origingame/engine/author';

export default file.effect({
  "look": {"kind": "emissive"},
  "doubleSided": true,
  "main": {
    "texture": ref("base/vfx/effekseer-starter/textures/Shock_wave_ring0011"),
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
        2,
        1
      ],
      "rotate": 0
    }
  }
});
