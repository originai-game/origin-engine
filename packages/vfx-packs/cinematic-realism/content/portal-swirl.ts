import { file, ref } from '@origingame/engine/author';

export default file.effect({
  "alpha": 0.8999999761581421,
  "look": {
    "kind": "emissive"
  },
  "doubleSided": true,
  "erosion": 0.3499999940395355,
  "noise": {
    "channel": "red",
    "uv": {
      "offset": [
        0,
        0
      ],
      "polar": true,
      "scroll": [
        0.3499999940395355,
        0.10000000149011612
      ],
      "tile": [
        3,
        1
      ],
      "rotate": 0
    }
  },
  "erosionSoftness": 0.4000000059604645,
  "erosionEdge": {
    "width": 0,
    "color": [
      1,
      1,
      1,
      1
    ]
  },
  "softDepth": 0.05000000074505806
});
