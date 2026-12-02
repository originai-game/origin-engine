import { file } from '@origingame/engine/author';
// Effekseer node 0.2.0.0.0.0.0.0 "Lance"
export default file.effect({
  "alpha": {
    "kind": "curve",
    "keys": [
      [
        0.0,
        0.0
      ],
      [
        0.0156,
        0.4641
      ],
      [
        0.0312,
        0.8122
      ],
      [
        0.0417,
        1.0
      ],
      [
        0.3906,
        1.0
      ],
      [
        0.875,
        1.0
      ],
      [
        1.0,
        0.0
      ]
    ]
  },
  "look": {"kind": "emissive", "opacity": 1},
  "doubleSided": true
});
