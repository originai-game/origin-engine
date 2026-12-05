import { file, ref } from '@origingame/engine/author';

// A lightning bolt striking.
export default file.vfx({
  "duration": 0.5,
  "looping": false,
  "events": [],
  "params": [],
  "elements": [
    {
      "at": 0, "life": 0.5,
      "offset": [0, 0, 0], "rotate": [0, 0, 0], "velocity": [0, 0, 0], "acceleration": [0, 0, 0],
      "node": { "kind": "flipbook", "asset": ref("@styles/shared/fx/bolt.flipbook.ts"), "size": 300, "blend": "alpha" }
    }
  ]
});
