import { file } from '@origingame/engine/author';
// Effekseer node 2 "破裂衝撃玉"
export default file.effect({
  "alpha": {
    "kind": "curve",
    "keys": [
      [
        0.0,
        1.0
      ],
      [
        0.6429,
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
