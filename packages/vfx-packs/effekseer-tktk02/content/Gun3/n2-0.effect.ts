import { file } from '@origingame/engine/author';
// Effekseer node 2.0 "Ring"
export default file.effect({
  "alpha": {
    "kind": "curve",
    "keys": [
      [
        0.0,
        0.0
      ],
      [
        0.1667,
        1.0
      ],
      [
        0.6667,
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
