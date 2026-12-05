import { file, ref } from '@origingame/engine/author';

// A hit a shield takes: the ring it rings with, and shards of it.
export default file.vfx({
  "duration": 1.0,
  "looping": false,
  "events": [],
  "params": [],
  "elements": [
    {
      "at": 0, "life": 0,
      "offset": [0, 0, 0], "rotate": [0, 0, 0], "velocity": [0, 0, 0], "acceleration": [0, 0, 0],
      "node": { "kind": "emitter", "seed": 0, "asset": ref("@styles/shared/fx/hit/ring.particles.ts") }
    },
    {
      "at": 0, "life": 0,
      "offset": [0, 0, 0], "rotate": [0, 0, 0], "velocity": [0, 0, 0], "acceleration": [0, 0, 0],
      "node": { "kind": "emitter", "seed": 1, "asset": ref("@styles/shared/fx/hit/flash.particles.ts") }
    },
    {
      "at": 0.03, "life": 0,
      "offset": [0, 0, 0], "rotate": [0, 0, 0], "velocity": [0, 0, 0], "acceleration": [0, 0, 0],
      "node": { "kind": "emitter", "seed": 2, "asset": ref("@styles/shared/fx/hit/shards.particles.ts") }
    }
  ]
});
