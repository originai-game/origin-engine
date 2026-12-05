import { file, ref } from '@origingame/engine/author';

// A hit a shield took: a ring off the guard and its shards.
export default file.vfx({
  "duration": 0.9,
  "looping": false,
  "events": [],
  "params": [],
  "elements": [
    {
      "at": 0,
      "life": 0,
      "offset": [0, 0, 0],
      "rotate": [0, 0, 0],
      "velocity": [0, 0, 0],
      "acceleration": [0, 0, 0],
      "node": {
        "kind": "emitter",
        "seed": 0,
        "asset": ref("@styles/shared/fx/hit/ring.particles.ts")
      }
    },
    {
      "at": 0.02,
      "life": 0,
      "offset": [0, 0, 0],
      "rotate": [0, 0, 0],
      "velocity": [0, 0, 0],
      "acceleration": [0, 0, 0],
      "node": {
        "kind": "emitter",
        "seed": 1,
        "asset": ref("@styles/shared/fx/hit/shards.particles.ts")
      }
    }
  ]
});
