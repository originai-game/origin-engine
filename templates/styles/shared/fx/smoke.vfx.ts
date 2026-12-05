import { file, ref } from '@origingame/engine/author';

// A puff of smoke rolling out and thinning.
export default file.vfx({
  "duration": 0.9,
  "looping": false,
  "events": [],
  "params": [],
  "elements": [
    {
      "at": 0, "life": 0.9,
      "offset": [0, 0, 0], "rotate": [0, 0, 0], "velocity": [0, 0, 0], "acceleration": [0, 0, 0],
      "node": { "kind": "flipbook", "asset": ref("@styles/shared/fx/smoke.flipbook.ts"), "size": 240, "blend": "alpha" }
    }
  ]
});
