import { file } from '@origingame/engine/author';
// Effekseer node 0.0.3 "Node"
export default file.effect({
  "main": {
    "texture": {
      "$ogRef": "base/vfx/effekseer-magicalxspiral/textures/ShockWave4"
    },
    "channel": "rgba",
    "uv": {
      "tile": [
        16.0,
        1.0
      ]
    }
  },
  "alpha": {
    "kind": "curve",
    "keys": [
      [
        0.0,
        1.0
      ],
      [
        0.9167,
        1.0
      ],
      [
        1.0,
        0.0
      ]
    ]
  },
  "look": {"kind": "emissive"},
  "doubleSided": true
});
