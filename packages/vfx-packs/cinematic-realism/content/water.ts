import { file, ref } from '@origingame/engine/author';

export default file.effect({
  "alpha": {
    "kind": "curve",
    "keys": [
      [
        0,
        0
      ],
      [
        0.08,
        0.52
      ],
      [
        0.4,
        0.22
      ],
      [
        1,
        0
      ]
    ]
  },
  "look": {
    "kind": "emissive",
    "opacity": 0.8,
    "exposureWeight": 0.8
  },
  "doubleSided": true,
  "softDepth": 0.005
});
