import { file } from '@origingame/engine/author';

// Fire at 4 times display white at its core: bright enough to bloom, dim
// enough that smoke in front of it visibly hides it (85% opaque smoke
// lets 0.6 of white through, where a fire of 30 would still be white).
export default file.particles({
  "colorOverLife": [
    [0, [4, 1.1, 0.2, 0]],
    [0.15, [4, 1.1, 0.2, 1]],
    [1, [1, 0.15, 0.03, 0]]
  ],
  "gravity": [0, 1.5, 0],
  "lifetime": [0.8, 1.2],
  "look": { "kind": "emissive" },
  "prewarm": true,
  "rate": 60,
  "shape": { "kind": "sphere", "radius": 0.3, "surface": false },
  "size": [0.5, 0.9],
  "speed": [0.3, 0.8],
  "spread": 25
});
