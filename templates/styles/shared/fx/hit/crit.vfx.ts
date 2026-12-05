import { file, ref } from '@origingame/engine/author';

// A critical hit: the cut, the flash of the blow, a shock ring off it, streaks, then sparks that arc and fall.
export default file.vfx({
  "duration": 1.2,
  "looping": false,
  "events": [],
  "params": [],
  "elements": [
    {
      "at": 0, "life": 0,
      "offset": [0, 0, 0], "rotate": [0, 0, 0], "velocity": [0, 0, 0], "acceleration": [0, 0, 0],
      "node": { "kind": "emitter", "seed": 0, "asset": ref("@styles/shared/fx/hit/slash.particles.ts") }
    },
    {
      "at": 0.02, "life": 0,
      "offset": [0, 0, 0], "rotate": [0, 0, 0], "velocity": [0, 0, 0], "acceleration": [0, 0, 0],
      "node": { "kind": "emitter", "seed": 1, "asset": ref("@styles/shared/fx/hit/flash.particles.ts") }
    },
    {
      "at": 0.04, "life": 0,
      "offset": [0, 0, 0], "rotate": [0, 0, 0], "velocity": [0, 0, 0], "acceleration": [0, 0, 0],
      "node": { "kind": "emitter", "seed": 2, "asset": ref("@styles/shared/fx/hit/pop.particles.ts") }
    },
    {
      "at": 0.06, "life": 0,
      "offset": [0, 0, 0], "rotate": [0, 0, 0], "velocity": [0, 0, 0], "acceleration": [0, 0, 0],
      "node": { "kind": "emitter", "seed": 3, "asset": ref("@styles/shared/fx/hit/ring.particles.ts") }
    },
    {
      "at": 0.02, "life": 0,
      "offset": [0, 0, 0], "rotate": [0, 0, 0], "velocity": [0, 0, 0], "acceleration": [0, 0, 0],
      "node": { "kind": "emitter", "seed": 4, "asset": ref("@styles/shared/fx/hit/streaks.particles.ts") }
    },
    {
      "at": 0.06, "life": 0,
      "offset": [0, 0, 0], "rotate": [0, 0, 0], "velocity": [0, 0, 0], "acceleration": [0, 0, 0],
      "node": { "kind": "emitter", "seed": 5, "asset": ref("@styles/shared/fx/hit/sparks.particles.ts") }
    }
  ]
});
