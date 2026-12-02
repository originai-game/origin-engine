import { file } from '@origingame/engine/author';
// Effekseer node 0.0.3.2 "Shockwave"
export default file.effect({
  "alpha": {
    "kind": "curve",
    "keys": [
      [
        0.0,
        0.0
      ],
      [
        0.0909,
        0.7023
      ],
      [
        0.1364,
        1.0
      ],
      [
        0.7031,
        0.2972
      ],
      [
        0.8594,
        0.128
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
