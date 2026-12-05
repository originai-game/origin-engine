import { file, ref } from '@origingame/engine/author';

export default file.particles({
  "colorOverLife": [
    [0, [1, 1, 1, 1]],
    [0.5, [1, 1, 1, 0.8]],
    [1, [1, 1, 1, 0]]
  ],
  "drag": 2,
  "duration": 1,
  "lifetime": [0.25, 0.5],
  "look": {
    "kind": "emissive"
  },
  "looping": true,
  "maxParticles": 64,
  "rate": 70,
  "shape": {
    "kind": "sphere",
    "radius": 5,
    "surface": false
  },
  "size": [8, 16],
  "sizeOverLife": [
    [0, 1],
    [1, 0.1]
  ],
  "speed": [5, 30],
  "spread": 180,
  "texture": ref("@styles/shared/fx/sparkle.png")
});
