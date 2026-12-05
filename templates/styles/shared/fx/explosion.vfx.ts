import { file, ref } from '@origingame/engine/author';

// An explosion: the blast, its fireball and the smoke it leaves.
export default file.vfx({
  "duration": 0.7,
  "looping": false,
  "events": [],
  "params": [],
  "elements": [
    {
      "at": 0, "life": 0.7,
      "offset": [0, 0, 0], "rotate": [0, 0, 0], "velocity": [0, 0, 0], "acceleration": [0, 0, 0],
      "node": { "kind": "flipbook", "asset": ref("@styles/shared/fx/explosion.flipbook.ts"), "size": 320, "blend": "alpha" }
    }
  ]
});
