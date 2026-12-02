import { file } from '@origingame/engine/author';
// Effekseer node 2.0.3.0 "Ring"
export default file.effect({
  "alpha": {
    "kind": "curve",
    "keys": [
      [
        0.0,
        0.0
      ],
      [
        0.125,
        0.4375
      ],
      [
        0.25,
        0.75
      ],
      [
        0.375,
        0.9375
      ],
      [
        0.5,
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
