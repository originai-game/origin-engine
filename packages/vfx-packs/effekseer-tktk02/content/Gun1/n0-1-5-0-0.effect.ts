import { file } from '@origingame/engine/author';
// Effekseer node 0.1.5.0.0 "ｌｅｎｓ"
export default file.effect({
  "alpha": {
    "kind": "curve",
    "keys": [
      [
        0.0,
        0.0
      ],
      [
        0.1429,
        1.0
      ],
      [
        0.5714,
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
