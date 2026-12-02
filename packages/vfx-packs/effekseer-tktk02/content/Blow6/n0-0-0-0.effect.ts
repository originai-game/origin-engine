import { file } from '@origingame/engine/author';
// Effekseer node 0.0.0.0 "Ring"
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
        0.6667
      ],
      [
        0.2969,
        0.8698
      ],
      [
        0.4,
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
