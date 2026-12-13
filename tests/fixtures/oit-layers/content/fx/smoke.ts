import { file } from '@origingame/engine/author';

// Large, dense smoke: big enough to draw at half resolution at low effects
// quality (particles/budget.rs).
export default file.particles({
  "colorOverLife": [
    [0, [0.35, 0.35, 0.36, 0]],
    [0.2, [0.35, 0.35, 0.36, 0.85]],
    [1, [0.4, 0.4, 0.42, 0]]
  ],
  "drag": 1,
  "gravity": [0, 0.6, 0],
  "lifetime": [1.6, 2.2],
  "look": { "kind": "medium" },
  "prewarm": true,
  "rate": 24,
  "shape": { "kind": "sphere", "radius": 0.4, "surface": false },
  "size": [1.4, 2],
  "sizeOverLife": [[0, 0.6], [1, 1.4]],
  "softDistance": 0.3,
  "speed": [0.2, 0.5],
  "spread": 30
});
