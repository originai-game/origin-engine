import { file, ref } from '@origingame/engine/author';

// A hit on a weakness: a flash and streaks.
export default file.vfx({
  "duration": 0.6,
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
        "asset": ref("@styles/shared/fx/hit/flash.particles.ts")
      }
    },
    {
      "at": 0,
      "life": 0,
      "offset": [0, 0, 0],
      "rotate": [0, 0, 0],
      "velocity": [0, 0, 0],
      "acceleration": [0, 0, 0],
      "node": {
        "kind": "emitter",
        "seed": 1,
        "asset": ref("@styles/shared/fx/hit/streaks.particles.ts")
      }
    }
  ]
});
