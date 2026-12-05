import { file, ref } from '@origingame/engine/author';

// Ice bursting into shards.
export default file.vfx({
  "duration": 0.7,
  "looping": false,
  "events": [],
  "params": [],
  "elements": [
    {
      "at": 0, "life": 0.7,
      "offset": [0, 0, 0], "rotate": [0, 0, 0], "velocity": [0, 0, 0], "acceleration": [0, 0, 0],
      "node": { "kind": "flipbook", "asset": ref("@styles/shared/fx/ice.flipbook.ts"), "size": 280, "blend": "alpha" }
    }
  ]
});
