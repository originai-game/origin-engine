import { file } from '@origingame/engine/author';
// Effekseer node 0.0.0 "斬撃"
export default file.effect({
  "main": {
    "texture": {
      "$ogRef": "base/vfx/effekseer-tktk01/textures/Line01"
    },
    "channel": "rgba",
    "uv": {}
  },
  "alpha": {
    "kind": "curve",
    "keys": [
      [
        0.0,
        0.0
      ],
      [
        0.01,
        1.0
      ],
      [
        1.0,
        1.0
      ]
    ]
  },
  "look": {"kind": "emissive"},
  "doubleSided": true
});
