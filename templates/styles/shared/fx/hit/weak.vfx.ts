import { file, ref } from '@origingame/engine/author';

// A weak point struck: the pop, shards knocked loose, and the dust they leave.
export default file.vfx({
  "duration": 1.1,
  "looping": false,
  "events": [],
  "params": [],
  "elements": [
    {
      "at": 0, "life": 0,
      "offset": [0, 0, 0], "rotate": [0, 0, 0], "velocity": [0, 0, 0], "acceleration": [0, 0, 0],
      "node": { "kind": "emitter", "seed": 0, "asset": ref("@styles/shared/fx/hit/pop.particles.ts") }
    },
    {
      "at": 0, "life": 0,
      "offset": [0, 0, 0], "rotate": [0, 0, 0], "velocity": [0, 0, 0], "acceleration": [0, 0, 0],
      "node": { "kind": "emitter", "seed": 1, "asset": ref("@styles/shared/fx/hit/shards.particles.ts") }
    },
    {
      "at": 0.05, "life": 0,
      "offset": [0, 0, 0], "rotate": [0, 0, 0], "velocity": [0, 0, 0], "acceleration": [0, 0, 0],
      "node": { "kind": "emitter", "seed": 2, "asset": ref("@styles/shared/fx/hit/puff.particles.ts") }
    },
    {
      "at": 0, "life": 0,
      "offset": [0, 0, 0], "rotate": [0, 0, 0], "velocity": [0, 0, 0], "acceleration": [0, 0, 0],
      "node": { "kind": "emitter", "seed": 3, "asset": ref("@styles/shared/fx/hit/streaks.particles.ts") }
    }
  ]
});
