import { file, ref } from '@origingame/engine/author';

// A flame burning.
export default file.vfx({
  "duration": 1.0,
  "looping": true,
  "events": [],
  "params": [],
  "elements": [
    {
      "at": 0, "life": 1.0,
      "offset": [0, 0, 0], "rotate": [0, 0, 0], "velocity": [0, 0, 0], "acceleration": [0, 0, 0],
      "node": { "kind": "flipbook", "asset": ref("@styles/shared/fx/fire.flipbook.ts"), "size": 200, "blend": "alpha" }
    }
  ]
});
