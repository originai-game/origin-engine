import { file, ref } from '@origingame/engine/author';

// A burst of magic: a sigil flares and scatters.
export default file.vfx({
  "duration": 0.8,
  "looping": false,
  "events": [],
  "params": [],
  "elements": [
    {
      "at": 0, "life": 0.8,
      "offset": [0, 0, 0], "rotate": [0, 0, 0], "velocity": [0, 0, 0], "acceleration": [0, 0, 0],
      "node": { "kind": "flipbook", "asset": ref("@styles/shared/fx/magic.flipbook.ts"), "size": 260, "blend": "alpha" }
    }
  ]
});
