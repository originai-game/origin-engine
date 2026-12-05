import { file } from '@origingame/engine/author';
// Effekseer node 1.2 "地面リンググロー"
export default file.effect({
  "alpha": {
    "kind": "curve",
    "keys": [
      [
        0.0,
        0.0
      ],
      [
        0.2,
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
