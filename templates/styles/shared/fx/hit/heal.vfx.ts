import { file, ref } from '@origingame/engine/author';

// A heal: wisps that rise and the motes that twinkle around them.
export default file.vfx({
  "duration": 1.3,
  "looping": false,
  "events": [],
  "params": [],
  "elements": [
    {
      "at": 0, "life": 0,
      "offset": [0, 0, 0], "rotate": [0, 0, 0], "velocity": [0, 0, 0], "acceleration": [0, 0, 0],
      "node": { "kind": "emitter", "seed": 0, "asset": ref("@styles/shared/fx/hit/wisps.particles.ts") }
    },
    {
      "at": 0.08, "life": 0,
      "offset": [0, 0, 0], "rotate": [0, 0, 0], "velocity": [0, 0, 0], "acceleration": [0, 0, 0],
      "node": { "kind": "emitter", "seed": 1, "asset": ref("@styles/shared/fx/hit/motes.particles.ts") }
    }
  ]
});
